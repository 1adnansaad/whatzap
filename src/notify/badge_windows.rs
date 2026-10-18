//! The Windows taskbar badge, applied as a shell overlay to the app's button.

use std::time::{Duration, Instant};

use crate::i18n::Locale;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RPC_E_CHANGED_MODE, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, DestroyIcon, HICON, RegisterWindowMessageW, WM_NCDESTROY,
};
use windows::core::PCWSTR;

const ICON_SIZE: usize = 16;

/// The dot's radius in icon pixels; Windows scales the 16px overlay with the DPI.
const DOT_RADIUS: f32 = 6.0;

const BADGE_COLOR: [u8; 4] = [220, 53, 69, 255];

/// Attempts at one count before waiting for the taskbar to announce itself.
const MAX_ATTEMPTS: u8 = 5;
const FIRST_RETRY: Duration = Duration::from_millis(500);

/// The unread total, kept on the interface thread for the window to apply.
#[derive(Default)]
pub struct Badge {
    shown: Option<u32>,
}

impl Badge {
    /// Records the unread total.
    pub fn set(&mut self, count: u32) {
        self.shown = Some(count);
    }

    /// The latest unread total, once one is known.
    pub fn count(&self) -> Option<u32> {
        self.shown
    }
}

/// One window's taskbar overlay: what it shows and when to try again.
#[derive(Default)]
pub struct Taskbar {
    // Declared before `_com` so it is released while COM is still initialized.
    list: Option<ITaskbarList3>,
    _com: Option<ComGuard>,
    schedule: Schedule,
    /// Whether the hook for a recreated taskbar button has been installed,
    /// or failed to be; it is tried once per window.
    hook_tried: bool,
}

impl Taskbar {
    /// Shows `count` on `window`'s taskbar button, watching for Explorer to
    /// recreate the button so the overlay can be put back. Returns when to try
    /// again after a failure.
    pub fn show(
        &mut self,
        window: &impl HasWindowHandle,
        count: u32,
        locale: Locale,
    ) -> Option<Instant> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        let hwnd = handle.hwnd.get();
        if !std::mem::replace(&mut self.hook_tried, true) && !install_hook(hwnd) {
            log::debug!("could not watch for a recreated taskbar button");
        }
        if RECREATED.with(|marker| marker.replace(0) == hwnd) {
            self.reset();
        }
        self.update(hwnd, count, locale)
    }

    /// Forgets the applied overlay, as when Explorer recreates the button.
    pub fn reset(&mut self) {
        self.list = None;
        self.schedule = Schedule::default();
    }

    /// Shows `count` on the window's button when it differs from what is shown
    /// and no retry is pending. Returns when to try again after a failure.
    pub fn update(&mut self, hwnd: isize, count: u32, locale: Locale) -> Option<Instant> {
        let now = Instant::now();
        if !self.schedule.due(count, now) {
            return None;
        }
        match self.apply(hwnd, count, locale) {
            Ok(()) => {
                self.schedule.succeeded(count);
                None
            }
            Err(error) => {
                // Explorer may have restarted; the next attempt asks it afresh.
                self.list = None;
                let retry = self.schedule.failed(count, now);
                if retry.is_none() {
                    log::warn!("could not update the Windows taskbar badge: {error}");
                }
                retry
            }
        }
    }

    fn apply(&mut self, hwnd: isize, count: u32, locale: Locale) -> windows::core::Result<()> {
        let list = match &self.list {
            Some(list) => list,
            None => {
                if self._com.is_none() {
                    self._com = Some(ComGuard::new()?);
                }
                // SAFETY: COM is initialized on this thread, and TaskbarList is an
                // in-process server.
                let list: ITaskbarList3 =
                    unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)? };
                // SAFETY: HrInit must precede all other ITaskbarList calls.
                unsafe { list.HrInit()? };
                self.list.insert(list)
            }
        };
        apply_overlay(list, HWND(hwnd as *mut std::ffi::c_void), count, locale)
    }
}

/// Keeps COM initialized on the window thread while a taskbar list is held.
struct ComGuard(bool);

impl ComGuard {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: the window shell calls this on the window thread.
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if initialized.is_err() && initialized != RPC_E_CHANGED_MODE {
            return Err(initialized.into());
        }
        Ok(Self(initialized.is_ok()))
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: each successful CoInitializeEx on this thread needs one matching call.
            unsafe { CoUninitialize() };
        }
    }
}

/// Which count is shown, and the backoff for one that failed to apply.
#[derive(Default)]
struct Schedule {
    applied: Option<u32>,
    retry: Option<Retry>,
}

struct Retry {
    count: u32,
    attempts: u8,
    /// `None` once the attempts are spent.
    at: Option<Instant>,
}

impl Schedule {
    fn due(&self, count: u32, now: Instant) -> bool {
        if self.applied == Some(count) {
            return false;
        }
        match &self.retry {
            Some(retry) if retry.count == count => retry.at.is_some_and(|at| now >= at),
            _ => true,
        }
    }

    fn succeeded(&mut self, count: u32) {
        self.applied = Some(count);
        self.retry = None;
    }

    /// Returns when to try again, or `None` when this count has had its attempts.
    fn failed(&mut self, count: u32, now: Instant) -> Option<Instant> {
        let attempts = match &self.retry {
            Some(retry) if retry.count == count => retry.attempts + 1,
            _ => 1,
        };
        let at = (attempts < MAX_ATTEMPTS)
            .then(|| now + FIRST_RETRY * 2u32.pow(u32::from(attempts - 1)));
        self.retry = Some(Retry {
            count,
            attempts,
            at,
        });
        at
    }
}

/// Uses the taskbar's overlay API, which also updates pinned and grouped buttons.
fn apply_overlay(
    list: &ITaskbarList3,
    hwnd: HWND,
    count: u32,
    locale: Locale,
) -> windows::core::Result<()> {
    if count == 0 {
        // SAFETY: a null icon removes this window's overlay.
        return unsafe { list.SetOverlayIcon(hwnd, HICON::default(), PCWSTR::null()) };
    }

    let mut pixels = overlay_rgba(count);
    let mut and_mask = [0u8; ICON_SIZE * ICON_SIZE / 8];
    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if pixel[3] == 0 {
            and_mask[index / 8] |= 1 << (7 - index % 8);
        }
        // CreateIcon takes BGRA.
        pixel.swap(0, 2);
    }
    // SAFETY: both buffers cover the entire 16x16 image for this call.
    let icon = unsafe {
        CreateIcon(
            None,
            ICON_SIZE as i32,
            ICON_SIZE as i32,
            1,
            32,
            and_mask.as_ptr(),
            pixels.as_ptr(),
        )?
    };
    let description: Vec<u16> = description(count, locale)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: the window and icon are valid for the duration of this call.
    let result = unsafe { list.SetOverlayIcon(hwnd, icon, PCWSTR(description.as_ptr())) };
    // SAFETY: the taskbar copies the icon before SetOverlayIcon returns. A
    // failure here leaks one small icon and must not undo a shown overlay.
    let _ = unsafe { DestroyIcon(icon) };
    result
}

/// The accessible text of the overlay.
fn description(count: u32, locale: Locale) -> String {
    crate::i18n::ngettext(locale, "{} unread message", "{} unread messages", count)
        .replace("{}", &count.to_string())
}

thread_local! {
    /// The window whose taskbar button Explorer recreated, set by the
    /// subclass and taken by the next [`Taskbar::show`].
    static RECREATED: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

const SUBCLASS_ID: usize = 0x5a46_5442;

fn button_created_message() -> u32 {
    static MESSAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MESSAGE.get_or_init(|| {
        // SAFETY: RegisterWindowMessageW reads this static null-terminated string.
        unsafe { RegisterWindowMessageW(windows::core::w!("TaskbarButtonCreated")) }
    })
}

fn install_hook(hwnd: isize) -> bool {
    if button_created_message() == 0 {
        return false;
    }
    // SAFETY: this runs on the window thread; the subclass is removed on WM_NCDESTROY.
    unsafe {
        SetWindowSubclass(
            HWND(hwnd as *mut std::ffi::c_void),
            Some(subclass),
            SUBCLASS_ID,
            0,
        )
        .as_bool()
    }
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass_id: usize,
    _reference_data: usize,
) -> LRESULT {
    if message == button_created_message() {
        RECREATED.with(|marker| marker.set(hwnd.0 as isize));
        // SAFETY: the live window needs a repaint to reapply its overlay.
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    } else if message == WM_NCDESTROY {
        // SAFETY: this removes our subclass before the window is destroyed.
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID);
        };
    }
    // SAFETY: all messages continue through the window's existing procedure.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

/// A solid red dot, antialiased at its edge, or nothing at zero.
fn overlay_rgba(count: u32) -> Vec<u8> {
    let mut rgba = vec![0; ICON_SIZE * ICON_SIZE * 4];
    if count == 0 {
        return rgba;
    }
    let center = ICON_SIZE as f32 / 2.0;
    for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (index % ICON_SIZE) as f32 + 0.5 - center;
        let y = (index / ICON_SIZE) as f32 + 0.5 - center;
        let coverage = (DOT_RADIUS + 0.5 - x.hypot(y)).clamp(0.0, 1.0);
        if coverage > 0.0 {
            *pixel = BADGE_COLOR;
            pixel[3] = (coverage * 255.0).round() as u8;
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_has_no_overlay_pixels() {
        assert!(overlay_rgba(0).iter().all(|channel| *channel == 0));
    }

    #[test]
    fn unread_messages_draw_a_smooth_dot_on_a_transparent_overlay() {
        for count in [1, 100] {
            let icon = overlay_rgba(count);
            let pixels = icon.as_chunks::<4>().0;
            assert_eq!(pixels[0], [0; 4]);
            assert_eq!(
                pixels[ICON_SIZE / 2 * ICON_SIZE + ICON_SIZE / 2],
                BADGE_COLOR
            );
            assert!(pixels.iter().any(|pixel| (1..255).contains(&pixel[3])));
        }
    }

    #[test]
    fn description_agrees_with_the_count() {
        assert_eq!(description(1, Locale::English), "1 unread message");
        assert_eq!(description(3, Locale::English), "3 unread messages");
    }

    #[test]
    fn an_applied_count_is_not_applied_again() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        assert!(schedule.due(2, now));
        schedule.succeeded(2);
        assert!(!schedule.due(2, now));
        assert!(schedule.due(3, now));
    }

    #[test]
    fn a_failed_count_waits_for_its_backoff() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        let at = schedule.failed(2, now).unwrap();
        assert_eq!(at, now + FIRST_RETRY);
        assert!(!schedule.due(2, now));
        assert!(schedule.due(2, at));
        assert_eq!(schedule.failed(2, at), Some(at + FIRST_RETRY * 2));
        // A new count does not wait for the old one's backoff.
        assert!(schedule.due(3, now));
    }

    #[test]
    fn a_count_stops_retrying_after_its_attempts() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        for _ in 1..MAX_ATTEMPTS {
            assert!(schedule.failed(2, now).is_some());
        }
        assert_eq!(schedule.failed(2, now), None);
        assert!(!schedule.due(2, now + Duration::from_secs(3600)));
        // A changed count, or a recreated button, tries again.
        assert!(schedule.due(3, now));
        schedule = Schedule::default();
        assert!(schedule.due(2, now));
    }
}
