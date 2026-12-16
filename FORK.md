# Fork ledger

This checkout is a personal fork of [crmne/zapfast](https://github.com/crmne/zapfast).
Remotes: `upstream` is crmne/zapfast, `origin` is 1adnansaad/whatzap.

Every way this fork differs from upstream is listed below, with why, so an
upstream release can be taken without losing anything. The fork's commits
sit on top of upstream (`git log --oneline upstream/main..main`); this file
says what each one is for.

**Agents and contributors:** update this file in the same commit as any
change that makes the fork differ from upstream, and when a sync drops or
reworks one.

Synced to: upstream `v0.22.1` (`88786e7`, with fastframe 0.19 and
fastframe-ui, egui `b6bb69b`; 2026-12-15).

## Changes

### Ctrl+0 opens the search

- **What:** Ctrl+0 (Cmd+0 on macOS) focuses the chat and message search,
  like Ctrl+K. Upstream binds it to reset zoom.
- **Why:** a one-hand key for search next to Ctrl+1 to Ctrl+9.
- **Files:** `src/ui/keys.rs` (binding, `SHORTCUTS` row and its `does` arm,
  and upstream's test
  `numbered_shortcuts_do_not_wrap_missing_positions_and_zero_searches`),
  `src/macos.rs` (Actual Size menu item loses Cmd+0, and its accelerator
  test), `src/ui/settings.rs` (Zoom hint no longer mentions Ctrl+0),
  `docs/_guide/using-zapfast.md`, `docs/_reference/settings-and-files.md`.
- **Cost:** reset zoom has no shortcut; step back to 100% with Ctrl+Plus and
  Ctrl+Minus or the Settings buttons. The Zoom hint is a new English string,
  so other languages show it untranslated; the `.po` catalogs are left alone
  on purpose (upstream rewrites them often).

### Roomier message input

- **What:** `COMPOSER_PADDING` is 24 instead of 14, so a one-line message
  field is about 43pt tall on Windows instead of 36 (the 36pt
  `COMPOSER_CONTROL` floor used to win). The send and record buttons and the
  recording strip grow with it.
- **Why:** more breathing room around the text being typed.
- **Files:** `src/ui/conversation.rs` (the constant), `src/demo.rs` (a test
  comment that stated the old 40pt height, and
  `a_copy_across_messages_survives_rows_skipped_above`, which now lets the
  rows settle under a pointer before measuring: a pointer arriving shifts
  them, and with the taller input its press missed the text it aimed at;
  upstream's `preview_navigation_overlays_the_photo_on_hover`, which finds
  the viewer's arrows as 40pt circles, leaves out the send button, now
  about that size, by finding it once with the arrows hidden).
- **Cost:** the message list is about 7pt shorter.

### Own icon from the `branding/` folder

- **What:** `branding/icon.svg` (and optionally `icon-small.svg`,
  `icon.ico`) replaces the app icon: window, taskbar, tray, the in-app logo,
  and the exe's icon, which `build.rs` draws from the SVG at 16 to 256px.
  Without those files upstream's icon is the placeholder. Since 2026-12-16
  `branding/icon.svg` (the green phone in a speech bubble) is tracked, so
  every checkout builds with it; before, the folder was gitignored and the
  icon lived on one machine.
- **Why:** WhatZap's own icon in every build, while upstream icon updates
  still arrive for the placeholder.
- **Files:** `build.rs` (picks the files, skips with a warning an SVG that
  draws nothing, such as one wrapping a bitmap, exports `ZAPFAST_ICON_SVG`
  and `ZAPFAST_ICON_SMALL_SVG`, writes `OUT_DIR/icon.ico`), `src/util.rs`
  (`MARK`/`SMALL_MARK` read those variables; unit tests keep upstream's mark,
  whose shape they check), `Cargo.toml` (resvg as a build-dependency),
  `branding/icon.svg`, `branding/README.md`.
- **Cost:** macOS (`packaging/macos/icon-1024.*`, the menu-bar template,
  which assumes upstream's colours), the Windows installer and Linux packages
  keep upstream's icon. Merge conflicts are likely only if upstream rewrites
  `build.rs` or the `MARK` constants.

### Updates copy a merge prompt instead of installing

- **What:** the update dialog's one button is always "Copy merge prompt". It
  copies `assets/fork-merge-prompt.md` with this checkout's path, the running
  version and the release's version and URL filled in, asking an assistant to
  rebase this fork onto the release tag while keeping what this file lists,
  type checking only and leaving the other checks to me (as AGENTS.md's fork
  section says). Upstream's Download and "Restart to update" buttons never
  appear.
- **Why:** installing upstream's release would replace this build and drop
  every change here.
- **Files:** `src/updates.rs` (`merge_prompt` and its test),
  `src/ui/update.rs` (sets upstream's chosen action aside just before the
  button is drawn), `assets/fork-merge-prompt.md` (the wording; edit freely,
  keeping the `{placeholders}`, and no other `{`, which the test refuses).
  Since 0.21.3 it also offers to commit uncommitted fork work before the
  backup, runs FORK.md's per-sync checks, and lets `cargo check` update
  `Cargo.lock`.
- **Cost:** with Settings > "Download updates automatically" on, upstream's
  update is still downloaded in the background, though nothing installs it:
  keep that setting off.

### Choose the data folder

- **What:** a data folder is a whole profile (`config` with settings, the
  account list and themes; `state`; `cache`), as `AppDirs::under` lays it
  out. A fresh install asks before its window opens: "Standard location" or a
  folder. Later, Settings > Files > Data folder > Change… (or Use default) and
  a line on the link screen leave a choice for the next start. An empty folder
  receives the current data (archive keys copied to the new paths and read
  back, folders renamed or, across drives, copied, checked and removed); a
  folder already holding ZapFast data is used as it is, and the current data
  stays where it was; anything else is refused. A folder whose archives have
  no key in this computer's keyring (copied by hand or from another computer)
  is refused too, as its history could not be read. A linked folder needs no
  new link. Changes run in `main.rs` while this copy holds the instance guard
  and before anything opens a file, and nothing changes if a step fails.
  `<standard config>.folder` (e.g. `%APPDATA%\paolino\zapfast\config.folder`)
  records the folder, `.move` beside it a pending change; the runtime lock
  stays at the standard place. `zapfast.lock` in the state folder keeps a
  second copy off a folder in use. `ZAPFAST_DATA_DIR` puts everything,
  runtime included, under one folder, so a dev build runs beside the daily
  copy with its own data.
- **Why:** keep the data where I choose, carry on from a folder set up earlier
  without linking again, and test builds without touching the real archive.
- **Files:** `src/data_folder.rs` (new: all logic and tests), `src/paths.rs`
  (`discover` = `relocate(standard())`), `src/main.rs` (first-launch choice,
  pending change, lock, toast), `src/lib.rs`, `src/archive/encryption.rs` and
  `src/archive.rs` (`has_archive_key`, a read-only keyring check),
  `src/model.rs` (`PickDataFolder`, `ChangeDataFolder`,
  `CancelDataFolderChange`), `src/backend.rs` (`Command::PickDataFolder`,
  `Event::DataFolderPicked`), `src/backend/worker.rs` (the folder picker),
  `src/app.rs` (the actions and event), `src/ui/settings.rs` (the row),
  `src/ui/login.rs` (the link-screen line),
  `docs/_reference/settings-and-files.md`.
- **Cost:** English-only labels. A change needs a restart (quit and reopen).
  Old keyring entries are kept, so a backup restored to the old place still
  opens. A chosen folder on a drive that is missing at start fails the start
  until it is back or `config.folder` is removed. An upstream build would not
  read `config.folder` and would start from the standard place.

### Paper plane in the account switcher

- **What:** each linked account in the menu under our own picture (beside
  "Chats") has a paper plane between its name and number and the check or
  unread count, left of the bell 0.21 added to mute an account. It opens that
  account's chat with ourselves, switching to the account first when it is not
  the one on screen (`Action::MessageYourself`, the same as the New chat
  dialog's "Message yourself" row).
- **Why:** one click to the self chat.
- **Files:** `src/ui/accounts.rs` (`account_row` and `menu`, and
  `RowClick::Yourself` beside upstream's `Row` and `Bell`), `src/demo.rs`
  (`the_switchers_paper_plane_messages_yourself`),
  `docs/_guide/getting-started.md`.
- **Cost:** the name and number column is 32pt narrower and ellipsizes
  sooner. The tooltip reuses the translated "Message yourself" string.

### Agents ask the user to run and look

- **What:** a section at the end of `AGENTS.md`, "What the agent runs (this
  fork)": agents write the code and its tests and run only `cargo check`
  (with `--all-features` when feature-gated code changed). The user runs
  fmt, clippy, tests and doc, and anything that means running the app and
  watching it (including `--demo-shot`); agents hand over those steps. Each
  iteration that passes `cargo check` is committed and pushed before the
  hand-over, and fixes come as new commits.
- **Why:** the user checks how things look and feel, and runs the slow
  checks; agents check that the code compiles.
- **Files:** `AGENTS.md` (appended section only).
- **Cost:** none. Kept at the end of the file because upstream edits
  `AGENTS.md` often, so a sync should only conflict if upstream appends too
  (0.20 appended an account-wide "Pull requests" section; ours follows it).

### Named WhatZap, crediting ZapFast

- **What:** the window title, tray, notifications (and the Windows toast
  name), link screen, About, macOS menus, dialogs, messages and shortcut list
  say WhatZap, as do calls' messages, the volume mixer's name for our sounds,
  the exe's product name, the pack name on stickers made here, and the name
  the phone lists under Linked devices, `WhatZap (hostname)` with upstream's
  hostname suffix (WhatsApp reads it only when linking, so it shows after
  the next link). With chats loaded, the
  pane without an open chat says "A modified fork of ZapFast" instead of
  "Select a chat on the left.", "ZapFast" linking to the original repository
  (`CARGO_PKG_REPOSITORY`).
- **Why:** this fork's own name, with credit to the project it comes from.
- **Files:** user-visible strings in `src/main.rs`, `src/app.rs`,
  `src/notify.rs` (including the name fastframe-notifications registers as
  the Windows toast's `DisplayName`), `src/app/calls.rs`, `src/calls.rs`,
  `src/camera.rs`, `src/backend/worker/calls.rs`, `src/archive/chat_export.rs`
  (the export's first line) and `src/backend/worker/chat_export.rs` (0.21),
  `Cargo.toml` (`[[bin]]` is `WhatZap`, so the file is `WhatZap.exe`; the
  package and library stay `zapfast`), `src/main.rs` (`allow(non_snake_case)`
  for that crate name), `tests/update_flags.rs` (`CARGO_BIN_EXE_WhatZap`),
  `src/macos.rs`,
  `src/data_folder.rs`, `src/paths.rs`, `src/backend/worker.rs` (since 0.22
  `archive_failure` says the keyring's messages, which `src/archive/encryption.rs`
  keeps in upstream's words, with the name swapped; `src/ui/login.rs`'s test
  quotes them as shown), `src/backend/sticker_maker.rs` (the pack name),
  `src/backend/worker/interactive/replies.rs` and `src/ui/` (`conversation.rs`
  also has `fork_line`; `keys.rs`'s `does`, 0.22's translated shortcut list,
  says the renamed rows), tests that quote them (`app.rs`, `main.rs`,
  `demo.rs`, `chat_export.rs`'s `WRITTEN`), `build.rs` (`ProductName`,
  `FileDescription`). The tray's items go through `tray_label` in `app.rs`,
  which 0.22 also calls when the language changes.
- **Kept as upstream on purpose:** every identifier, so the link, archive key
  and data stay put: crate and exe `zapfast`, `run_native("ZapFast")`,
  `app_id`, data folders, keyring service `rocks.zapfast.ZapFast`, AUMID,
  autostart entry names (`Autostart::new("zapfast", "ZapFast")` in
  `src/autostart.rs`: fastframe-autostart uses the name as the Windows Run
  value too, so since 0.20 the Linux entry's `Name=` says ZapFast again),
  `ZAPFAST_*` variables, the update slug, the OGG vendor tag. Update toasts,
  the update dialog and its settings say ZapFast because they name upstream's
  release; the macOS Login Items and camera-permission messages do because
  they name the bundle, and so does 0.21.3's macOS "Closing the window keeps
  ZapFast in the Dock" (the Dock shows the bundle). The link preview fetcher's User-Agent
  (`ZapFast/<version>`, what sites see) and the log line about an older
  ZapFast's files beside an account (`src/paths.rs`) stay as upstream too.
  `docs/`, `packaging/` and `assets/i18n/` are untouched. After an upstream
  sync, rename any new user-visible "ZapFast" string the same way.
- **Cost:** translated strings that named ZapFast (lock screen, the labels
  limit, read-only notes, locked-chat dialogs) are new msgids, so other
  languages show them in English. The group-call messages (0.20) and the
  "could not save the change" archive toast (0.21) instead translate
  upstream's text and then swap the name, so they stay translated (upstream's
  test checks the German group-call one), and so do the strings 0.22 made
  translatable (tray, macOS menus, errors, the startup failure dialog, the
  keyring messages). A sticker pack's "Only packs made in ZapFast" stays as
  upstream: the worker only logs it. Installers, the macOS bundle, Linux
  packages and the docs site still say ZapFast. The release workflow and
  `packaging/windows/zapfast.iss` still expect `zapfast.exe`. A Windows
  start-at-login entry made by `zapfast.exe` points at that file until it is
  turned off and on again in Settings.

### yt-dlp tab in the picker

- **What:** a fourth picker tab, yt-dlp, beside Emoji, GIF and Stickers. A
  strip of site tabs like the sticker shelves (YouTube, X, Instagram,
  Facebook, TikTok, and a link icon for any other site yt-dlp reads) sits
  over a field: YouTube searches or takes a link, the others take a link.
  Results show as cards with thumbnail, length and title, and two buttons.
  Send fetches the video (H.264/AAC MP4, at most 720p, under the 64 MB
  attachment limit) and sends it to the open chat with the reply that was
  open, through `send_files`. Download fetches it into the download folder
  (the Settings one itself, not 0.21's account and chat folders inside it,
  since it came from no chat; else the system's Downloads); a saved card's
  button then shows its folder, and Send uses the saved file. The picker stays
  open and the card shows the download's progress, read from yt-dlp's
  `--progress-template` lines; a failure replaces the card's title.
  The yt-dlp program is run directly, no Rust crate: from `PATH` first, else
  a copy downloaded from yt-dlp's GitHub release when the tab's button is
  clicked, checked against `SHA2-256SUMS`, and updated with `yt-dlp -U` once
  a week. ffmpeg is optional (needed above YouTube's 360p single files): from
  `PATH`, or on Windows yt-dlp's shared FFmpeg build (about 85 MB) on request,
  checked against `checksums.sha256`. Runs hide their console window on
  Windows and pass the Proxy setting as `--proxy`.
- **Why:** send videos from the sites I use without saving them by hand.
- **Files:** `src/ytdlp.rs` (new: types, finding and installing the tools,
  search, download, tests), `src/backend/worker/ytdlp.rs` (new: the worker
  side), `src/ui/picker/ytdlp.rs` (new: the tab and its tests),
  `assets/icons/{youtube,instagram,facebook}.svg` (Lucide) and
  `{x-logo,tiktok}.svg` (drawn here; the link icon is upstream's since 0.20),
  `src/theme.rs` (icon table),
  `src/ui/picker.rs` (tab entry and match arm), `src/model.rs`
  (`PickerTab::YtDlp`, four actions), `src/backend.rs` (commands and
  events), `src/backend/worker.rs` (dispatch, read-only check), `src/app.rs`
  (`ytdlp` state, actions, events, test), `src/paths.rs`
  (`AccountDirs::tools_dir`), `src/lib.rs`,
  `src/demo.rs` (`ytdlp`, `ytdlp-missing`),
  `docs/_reference/settings-and-files.md`, `docs/_reference/how-it-links.md`.
- **Cost:** only YouTube can be searched (yt-dlp searches no other of these
  sites). The ffmpeg download is Windows only; elsewhere install it with the
  package manager. Downloads of the tools use the Proxy setting; yt-dlp gets
  it on its command line, where other local users could see it. A video
  over 64 MB is refused. Without ffmpeg, a site that serves only streams in
  pieces may not send. No browser cookies are passed, so posts that need a
  login (common on Instagram and Facebook) fail with yt-dlp's message.
  English-only labels. Tools live in `cache/yt-dlp/`, so clearing the cache
  means downloading them again. With ffmpeg the picture and the sound come
  down one after the other, so the bar steps back a little when the sound
  starts. A download cannot be cancelled.

### Red dot on the Windows taskbar button

- **What:** the unread overlay on the taskbar button is a solid red dot,
  antialiased, instead of upstream's pixel-font count (`99+` above 99).
  `DOT_RADIUS` sets its size.
- **Why:** the hand-drawn 16px digits looked blocky, more so once Windows
  scales the overlay for the display.
- **Files:** since 0.20 upstream draws the overlay in fastframe-dock, so
  `src/notify/badge_windows.rs` is a copy of fastframe-dock v0.14.1's Windows
  `Taskbar` (still identical in v0.17.1, which 0.21.3 uses, and at
  `eef4014`, the fastframe 0.18 pin of the 2026-12-04 sync; fastframe 0.19.0,
  `f90acaa`, of the 0.22.0 sync only added the `Debug` impl copied here) (same API, its
  retry schedule and recreated-button hook) with the dot's `overlay_rgba`, and
  its tests. `src/notify.rs` exports it in place of `fastframe_dock::Taskbar`;
  `Cargo.toml` adds the `Win32_Graphics_Gdi` and `Win32_UI_Shell` features to
  `windows`. `docs/_guide/using-zapfast.md`.
- **Cost:** the button no longer shows how many; the overlay's accessible
  text still says "N unread messages". Fixes upstream makes to
  fastframe-dock's Windows overlay must be copied by hand (compare
  `crates/fastframe-dock/src/windows.rs` at each sync), and a change to its
  `Taskbar` API breaks the build until this copy follows.

### Paste file path in the plus menu

- **What:** the composer's **+** menu has "Paste file path" under "Send files"
  and "Send as document". It reads the clipboard's text and stages every file
  it names by its full path, as the file picker would. Nothing usable shows a
  toast. Whenever the message box's text names a file by its full path, typed
  or pasted (Explorer's "Copy as path", quoted or not, alone or among other
  words), a strip above the box offers "Attach file.pdf?" (or "Attach N
  files?"), as the link preview offers a link's card: Attach, or Tab while
  the box has focus, stages the files and takes their paths out of the text,
  which stays as the caption; × keeps them as text until the box is emptied
  or the chat changes. While the box has focus a "Tab" key cap shows beside
  Attach. Paths are read however a system writes them
  (`written_path`): `\` or `/`, double, single, back or curly quotes,
  `file:///` links (percent-decoded), `~`, `%VAR%`, `$VAR`, `${VAR}` and
  `$env:VAR`, `\\?\` long paths, Git Bash's, Cygwin's and WSL's `/c/…` on
  Windows, and a shell's `\ ` escapes elsewhere.
- **Why:** attach a file whose path I already copied or typed without browsing
  to it.
- **Files:** `src/model.rs` (`Action::AttachCopiedPaths`),
  `src/ui/conversation.rs` (`composer_tools_menu`, `path_suggestion_strip` and
  its `PathScan`, kept in egui's memory and redone only when the text
  changes, and `tab_attaches_paths`), `src/ui/mod.rs` (Tab leaves the main
  view's Tab order while the strip offers), `src/ui/keys.rs` (`SHORTCUTS`
  row and its `does` arm), `src/app.rs` (the action, `paths_in`, `written_path`,
  `expand_variables`, `without_paths` and their tests), `src/proxy.rs`
  (`percent_decode` made `pub(crate)`), `src/demo.rs` (`paste-path`,
  `tab_attaches_what_the_path_strip_offers`, and upstream's
  `the_plus_menu_sends_files_or_creates_a_poll_and_closes`, which clicks rows
  by position and now knows the fourth of six, under 0.22's Take photo),
  `docs/_guide/using-zapfast.md`.
  Upstream's paste handling (`take_clipboard_paste`) is untouched.
- **Cost:** English-only labels. Folders and network paths (`\\server`) are
  skipped. An unquoted path is found among other words only from a word that
  starts it (a drive letter, `/`, `\`, `~`, `%`, `$` or `file:`), up to 12
  words long. While the strip shows, Tab in the box attaches instead of
  moving focus (× first, to Tab away). The lookups run on the interface
  thread when the text changes, so a mapped drive that has gone away can
  stall a keystroke.

### Attach a video or media file from a link in the message box

- **What:** the strip that offers a typed or pasted path (`offer_strip`,
  shared since) also offers the message box's first link when it names one
  video on YouTube, X, Instagram, Facebook, TikTok or Vimeo
  (`ytdlp::video_site`: a watch, short, status, reel, video or share link,
  not a home page or profile), or leads straight to a picture, video or
  sound, which the link preview's fetch now reports instead of giving up on
  a page that is not HTML (`link_preview::Probe::Media`, `Event::LinkMedia`).
  Attach, or Tab, takes the link out of the text, which stays as the
  caption, and fetches it. For a video it first turns into a quality strip
  (`quality_strip`): 360p, 480p, 720p or 1080p (`ytdlp::VIDEO_HEIGHTS`),
  picked with 1 to 4 while the box has focus (the key and the digit it would
  type are both taken) or a click, Tab again for 720p, × or Escape (read in
  `keys`, `choosing_quality`) back to the offer; the height goes through
  `Action::AttachLink { video: Some(height) }`, `Command::AttachWebVideo`
  and `WebVideoUse::Attach` to `ytdlp::download`, whose format sort (`sort`)
  now takes it instead of the fixed 720 (the picker's send and save keep
  `DEFAULT_HEIGHT`). A video goes through yt-dlp into its cache
  (`Fetch::Fetched`), media through the preview's
  guarded client (proxy, no local addresses, up to the 64 MB attachment
  limit, two minutes; `Command::FetchLinkMedia` into the media cache's
  `from-links`, named after the link with the extension its type calls
  for). A strip shows "Fetching the video… 42%" meanwhile. The file is then
  staged in the chat that asked (`App::link_fetched` through upstream's
  `restore_attachments`, so another chat on screen keeps it in that chat's
  draft); a failure toasts why. × keeps the link as text for that chat.
- **Why:** send a video or picture from a link without saving it by hand.
- **Files:** `src/ytdlp.rs` (`video_site`, `Fetch::Fetched`, `VIDEO_HEIGHTS`,
  `DEFAULT_HEIGHT`, `sort`, a test),
  `src/backend/worker/ytdlp.rs` (`WebVideoUse`), `src/backend/worker/link_preview.rs`
  (`Probe`, `content_type`, `is_media`, `fetch_media`, `unused_path`, a
  test), `src/backend/worker.rs` (the commands, `fetch_link_media`, and
  `fetch_link_preview` reporting media), `src/backend.rs` (commands and
  events), `src/model.rs` (`Action::AttachLink`), `src/app.rs`
  (`LinkAttach`, `LinkMedia`, `link_attach`, `link_media`, `link_fetched`,
  the action and events, a test), `src/ui/conversation.rs`
  (`link_offer_strip`, `link_fetch_strip`, `offer_strip`, `key_cap`,
  `quality_strip`, `choosing_quality`), `src/ui/keys.rs` (Escape, a
  `SHORTCUTS` row and its `does` arm), `src/demo.rs`
  (`tab_attaches_the_video_a_link_names`),
  `docs/_guide/using-zapfast.md`, `docs/_reference/how-it-links.md`.
- **Cost:** English-only labels. Other sites yt-dlp reads are not offered (it
  reads too many to list; the picker's link tab still takes them). Media
  links are found only while link previews are on, as the preview fetch
  finds them, and not while files are staged. yt-dlp must be installed
  (from the picker's tab) or the attach fails with its message. A fetch
  cannot be cancelled. The quality is not probed: a site without the height
  asked gives the nearest below (the smallest above if none), a higher one can pass the 64 MB limit, and
  while the quality strip shows, 1 to 4 cannot be typed into the message.

### Draw on a picture before sending it

- **What:** the picture editor (Edit picture, and the cropper a pasted
  picture or camera photo opens in) has a pencil at the left of its bottom
  bar. With it down, six colours and Undo show beside it, the crop's frame
  stays put, and a drag over the picture draws a line about 5 points wide
  on screen. Lines are kept in the source picture's own pixels before any
  turn (`model::Doodle`, `PictureEdit::doodles`, `PictureOrigin::doodles`),
  so turning and cropping keep them on what they were drawn over and the
  editor reopens with them; Reset clears them. When the edit is kept,
  `Command::ApplyPictureEdit` carries them and the worker paints each line
  into the source with soft edges, as one coat, before it turns and crops
  (`picture_edit::paint_doodles`).
- **Why:** mark up a picture before sending it, as WhatsApp's own editor
  allows.
- **Files:** `src/model.rs` (`Doodle`, the two fields, `reset`),
  `src/ui/image_editor.rs` (`PEN_COLOURS`, `PEN_WIDTH`, `pen_id`, `Place`,
  `draw`, `paint_doodles`, `pen_controls`, `Change::Undo`, the crop's drag
  only hovering while the pen is down), `src/backend/picture_edit.rs`
  (`doodles` on `edit`, `edit_pasted`, `write` and `turned_and_cropped`,
  `paint_doodles`, `distance`, a test), `src/backend.rs` and
  `src/backend/worker.rs` (the command's field), `src/app.rs` (carried into
  the command and the origin), `src/demo/tour/session.rs`, `src/demo.rs`
  (`the_pen_draws_on_the_picture_being_edited`), `docs/_guide/using-zapfast.md`.
- **Cost:** English-only labels. Pointer only: the pen, colours and Undo
  are not in the editor's keys. No eraser, no width or text. A picture with
  lines is written again (as a JPEG unless it has see-through parts), as a
  crop is. Merge conflicts are likely where upstream changes the editor or
  `PictureEdit`.

### F11 full screen

- **What:** F11 toggles full screen (winit's borderless one, except on
  Windows, below). On Windows and
  Linux the title bar goes with it, so, as in Edge, the pointer at the top
  edge slides down a 32pt strip with "WhatZap", Minimize, Exit full screen
  and Close; it slides away once the pointer moves below it. Close goes
  through `Action::CloseWindow`, so it keeps WhatZap in the tray as the
  native button does. macOS keeps its own reveal. While a call fills the
  screen (0.20's call full screen), F11 and Exit full screen go through the
  call's own toggle (`Action::ToggleCallFullscreen`), so its button agrees.
  On Windows it is a borderless window over the monitor, one pixel taller
  than it, not winit's full screen: a window exactly the monitor's size let
  the graphics driver take the screen over, which blanked the whole screen
  for a moment on the way in and out. The taskbar is told the window fills
  the screen (`ITaskbarList2::MarkFullscreenWindow`), or it stays on top of
  it, and Windows 11's one-pixel window border and round corners are turned
  off meanwhile (`DWMWA_BORDER_COLOR`, `DWMWA_WINDOW_CORNER_PREFERENCE`),
  which otherwise drew a thin line round the screen. The window's size and
  maximized state come back afterwards, and the remembered geometry skips
  that time.
- **Why:** a distraction-free window, like Edge's F11.
- **Files:** `src/ui/mod.rs` (`full_screen`, `strip_shown`, `filling_screen`,
  the `borderless` module, their tests), `src/app.rs` (`sync_window_state`),
  `src/ui/keys.rs` (`SHORTCUTS` row and its `does` arm),
  `docs/_guide/using-zapfast.md`.
- **Cost:** English-only labels. No "press F11 to exit" hint on entry. The
  strip is drawn by the app, not Windows, so it has no snap layouts or
  window menu. On Windows the window hangs one pixel below the monitor, so a
  monitor stacked under it shows that row.

### Tray menu kept off the taskbar (patched tray-icon)

- **What:** `[patch.crates-io]` swaps tray-icon 0.27.0 (used through
  fastframe-tray, and directly for the macOS menu bar) for a copy whose
  Windows `show_tray_menu` calls `TrackPopupMenuEx` and excludes the
  rectangle of the taskbar (or overflow flyout) under the click. The menu
  then opens just above the taskbar instead of bottom-aligned at the
  pointer, partly over it.
- **Why:** with the taskbar set to auto-hide, the taskbar that pops up for
  the click stays above the menu and covered its bottom.
- **Files:** `Cargo.toml` (the patch line), `Cargo.lock`; the change itself
  is one commit (0b144da) on branch `menu-above-taskbar-0.27` of
  [1adnansaad/tray-icon](https://github.com/1adnansaad/tray-icon), made from
  upstream's tag `tray-icon-v0.27.0` (local clone: `D:\dev\tray-icon`). The
  0.25.1 version (84edf73, branch `menu-above-taskbar`) stays for older
  builds.
- **Cost:** goes against AGENTS.md's "do not patch upstream crates" rule,
  and its rule that patches point only at the maintainer's repositories, by
  choice. Keep that branch on GitHub: builds fetch the pinned rev. A fastframe
  or tray-icon bump past 0.27 makes the patch stop applying (Cargo warns
  "patch was not used"): cherry-pick the commit onto the new tag in a new
  branch, as the 2026-12-04 sync did, or drop it once tray-icon fixes this
  (0.27.0's `show_tray_menu` still uses `TrackPopupMenu`).

### Message any number from New chat

- **What:** typing or pasting a number into New chat's search (`+1 (555)
  123-4567`, `0044 ...`, plain digits) lists contacts by its digits, and from
  7 digits offers a "Message this number" row on top. Clicking it, or Enter in
  the field (0.21.3's Enter opens the highlighted first match, and this row
  is then the highlighted one), runs New contact's Message
  (`Action::NewContact` without a name):
  WhatsApp's registration check, then the chat opens, or a "not on WhatsApp"
  toast. No row for a listed contact's exact number, ourselves, or a locked
  chat.
- **Why:** start a chat with a number not in contacts without opening Add
  contact first.
- **Files:** `src/util.rs` (`typed_number` and its test), `src/ui/chats.rs`
  (`number_row`, `message_number`; `person_row` takes `fetch_picture`),
  `src/ui/dialogs.rs` (`new_chat` hands the digits to upstream's
  `contact_choices`, which New call and New group share, unchanged; counts
  the row in 0.21.3's list height and takes the highlight off the first
  contact while it shows),
  `docs/_guide/using-zapfast.md`.
- **Cost:** English-only label. A local number without its country code
  (`0300...`) is not converted and fails the check. Upstream's
  `util::international_phone` (0.20, for New contact) rejects the `00`
  prefix, so `typed_number` stays separate. No profile picture on the
  row, so typing never asks for a stranger's.

### Tray icon without an unread count

- **What:** the tray icon stays the plain icon. 0.21 redraws it with the
  number of unread chats (up to 9+); the fork never does.
- **Why:** no message marks, read or unread, in the tray; the taskbar
  button's red dot already says there are unread chats.
- **Files:** `src/app.rs` (`sync_tray` no longer sets a badged icon, and the
  `tray_badge` field is gone), `docs/_guide/using-zapfast.md`. Upstream's
  badge drawing in `src/util.rs` (`tray_icons`, `badged`) is left in place,
  unused, so syncs do not conflict there.
- **Cost:** none known.

### Key hints while Ctrl is held

- **What:** holding Ctrl (Command on macOS) by itself for 0.4 s puts a key cap
  at the right end of the first nine chat rows, "Ctrl+1" to "Ctrl+9", the
  chats those keys open. Any key, click or wheel while it is held keeps the
  hints away until it is let go, so Ctrl+C never flashes them. The modifier
  keys' own presses do not count: crmne/egui reports them as keys
  (`Key::ControlLeft`), and Windows repeats them while held, which kept the
  hints from ever showing. Not while a dialog, menu, picker or recording is
  up, as the shortcuts themselves are not. (Alt used to name the chats
  Alt+↑/↓ opened; since Alt+↑/↓ move between the message box and the
  messages, it shows nothing.)
- **Why:** as Claude Desktop shows its chats' keys while Ctrl is held.
- **Files:** `src/ui/keys.rs` (`track_modifier_hold`, run first in `handle`,
  `numbers_held`, and a test), `src/ui/chats.rs` (`key_hint`, drawn in
  `list`), `docs/_guide/using-zapfast.md`.
- **Cost:** English key names, as in the shortcuts dialog. The cap covers the
  row's time and badges while it shows. The collapsed list (Ctrl+B) and the
  search results show no hints.

### Alt+↑/↓ between the message box and the messages

- **What:** in a chat, Alt+↑ (Option+↑ on macOS) in the message box goes to
  the message list, on its current message, as Alt+2 does, and Alt+↓ in the
  list goes back to the message box. Alt+↓ in the box and Alt+↑ in the list
  do nothing. With focus anywhere else (the chat list, search, nothing),
  Alt+↑/↓ switch chats as upstream's do.
- **Why:** to reach a message and come back without the mouse.
- **Files:** `src/ui/keys.rs` (before the chat step in `handle`, a
  `SHORTCUTS` row and its `does` arm, and
  `alt_arrows_move_between_the_message_box_and_the_messages`), `src/demo.rs`
  (upstream's
  `switching_chats_by_keyboard_from_the_field_focuses_a_read_only_chats_list`
  and `a_menu_left_by_a_chat_switch_takes_no_focus_later` switch with
  Ctrl+Shift+] and [ instead), `src/demo/tour.rs` (the launch tour's chat
  switches press Ctrl+Shift+[ and ] instead of Alt+↑/↓),
  `docs/_guide/using-zapfast.md`.
- **Cost:** from the message box, upstream's Alt+↑/↓ chat switching is gone;
  Ctrl+Shift+[ and ] (as in WhatsApp) and Ctrl+1..9 still switch from there.
  English-only shortcut row.

### Quick reactions over the React control

- **What:** resting the pointer for a quarter of a second on the smiley
  (React) beside a hovered message shows a bar above it (below it at the top
  of the chat) with the message menu's quick reactions and its **+**. A click
  on an emoji reacts (or takes back our own), **+** opens the full picker,
  and either closes the bar until the pointer leaves. The bar stays while the
  pointer is on it. A click on the smiley itself still opens the full picker.
- **Why:** react with one move, without the menu or the picker.
- **Files:** `src/ui/conversation.rs` (`quick_reaction_row`, the menu's top
  row moved into a function both use, `QuickPick`, `reaction_bar` and
  `reaction_bar_area`, called from `reaction_affordance`), `src/demo.rs`
  (`resting_on_the_react_control_shows_the_quick_reactions`),
  `docs/_guide/using-zapfast.md`.
- **Cost:** pointer only, as upstream's hover controls are. Merge conflicts
  are likely where upstream changes the menu's reaction row or the hover
  controls.

### Menu key opens the message menu

- **What:** the keyboard's Menu (Applications) key opens the focused
  message's menu, as Shift+F10 does, in the message list (reached with
  Alt+↑ or Alt+2) and in the message box. The shortcuts dialog's row reads
  "Shift+F10 / Menu". Chat rows already took it through fastframe's
  `Menu::show_context`.
- **Why:** upstream's code says egui never reports the key, but egui 0.38
  reports it as `Key::Menu`.
- **Files:** `src/ui/keys.rs` (`message_keys` and its comment, the
  `SHORTCUTS` row), `src/ui/conversation.rs` (the message box's
  `keyboard_menu`), `src/demo.rs` (`the_menu_key_opens_the_message_menu`),
  `docs/_guide/using-zapfast.md`.
- **Cost:** drop this once upstream takes `Key::Menu` itself.

### Own video put away, and call controls that hide while idle

- **What:** in a video call an eye beside the full screen button ("Hide my
  video" / "Show my video") puts our own camera's picture away completely,
  and back; a click on the corner preview also puts it away. In a group call
  it takes our tile out of the grid while our camera runs. The camera keeps
  sending. The choice lives in egui memory under the call's generation, so
  the next call shows the picture again. Over the peer's picture (a group's
  video call), the controls along the bottom, the corner buttons and the
  pointer go after three seconds (`CONTROLS_IDLE`) with no pointer movement,
  click, wheel or key, and come back with any. They stay while the pointer
  is on them, while the device pickers are open, and while the keyboard has
  the focus. A group's tiles keep their places.
- **Why:** a clean picture, without our own face or the buttons over it.
- **Files:** `src/ui/call.rs` (`own_hidden`, `set_own_hidden`,
  `controls_shown`, `row_rect`, `CORNER`, `own_preview`, `corner_buttons`,
  `live`, `group_live`, a test), `docs/_guide/using-zapfast.md`.
- **Cost:** English-only labels. Merge conflicts are likely where upstream
  changes the call screen's layout.

### The chat list scrolls with the focus the arrows move

- **What:** with a chat row focused, ↑ and ↓ move the focus through the list
  and the list scrolls with it, keeping one row of room above and below the
  focused one (`theme::reveal_focus_with_room`, called by `chats::row`).
  `theme::reveal_due` now counts a focus change as a focused widget other
  than the one last revealed, as well as egui's `gained_focus`, so every
  widget revealed on focus also scrolls into view when the arrows bring
  focus to it.
- **Why:** egui never reports `gained_focus` for a move by the arrows (its
  pass begins with the new widget already as last frame's focus), so the
  focused row walked off the bottom of the list while it stayed put. And
  egui's arrow move goes to the nearest widget's centre: with the row above
  barely showing, ↑ jumped to the All chip over the list.
- **Files:** `src/theme.rs` (`reveal_due`, `reveal_focus_with_room`),
  `src/ui/chats.rs` (`row`), `src/demo.rs`
  (`arrows_through_the_chat_list_keep_the_focused_row_in_view`).
- **Cost:** drop the `reveal_due` part once egui reports arrow focus moves
  as gained.

### No GitHub automation from upstream

- **What:** upstream's whole `.github/` folder is gone: its workflows (CI,
  Policy, docs, packaging, release, triage), issue and pull request
  templates, triage config, sponsor button and the scripts the workflows run.
  The `upstream` remote's push URL is set to a dead one, so nothing can be
  pushed to crmne/zapfast from this checkout.
- **Why:** after the 0.21.3 push the workflows ran on this repository and
  failed (Policy refuses the tray-icon patch's source), mailing every failure.
  This repository is mine alone.
- **Files:** `.github/` (removed), `AGENTS.md` (the fork section's last
  bullet), `assets/fork-merge-prompt.md` (step 6 removes it again at each
  sync).
- **Cost:** no CI on this repository. A sync where upstream changed or added
  anything under `.github/` brings those files back or stops on a
  modify/delete conflict: remove them again (`git rm -r .github`).

## Dropped (upstream does it now)

- **Show in folder selects the file.** The fork's `opener::reveal` opened an
  attachment's folder with the file selected (Explorer's `/select,`,
  `open -R`, the file manager's `ShowItems`). Upstream shipped the same in
  #990 (dbe1c36, 0.22.0), with a toast and the download control back for a
  file that has gone, so ours went at the 2026-12-10 sync.

- **Ctrl+1 to Ctrl+9 open the nth chat.** Written here first; upstream
  shipped the same in #345 (b8c8aa5), so ours was discarded before it was
  committed.
- **Long text in one-line fields scrolls sideways.** The fork laid
  `bidi::layout_field` out on one row so a long search did not wrap; upstream
  did the same in #1224 (2a4a562, after 0.21.3), dropping the wrap width
  from its signature, so ours went at the 2026-12-04 sync.
- **Caret after Bengali clusters.** The fork's `bidi::settle_clusters`
  merged a cluster drawn in more glyphs than characters (Bengali ো and ৌ)
  so the caret stayed after what was typed. Upstream fixed it in crmne/egui's
  shaping itself (5e689b1, egui fork a22fbd8, after 0.21.3), which keeps one
  glyph per character, for Arabic, Tamil and Malayalam too, so ours went at
  the 2026-12-04 sync.
