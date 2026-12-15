//! Crops and turns a staged picture over the whole window, before it is sent,
//! and (fork, FORK.md) draws on it.

use egui::{Align, Color32, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::widgets;
use crate::app::{App, Pending};
use crate::model::{Action, CropEdge, Doodle, PictureCrop, PictureSource};
use crate::theme::{self, Icon};

/// Room left around the cropper, in points.
const MARGIN: f32 = 28.0;
/// Height of the row of controls above and below the picture.
const BAR: f32 = 44.0;
/// Side of a corner or edge handle, in points.
const HANDLE: f32 = 13.0;
/// How far around a handle a drag still counts as gripping it.
const GRIP: f32 = 22.0;
/// The crop's border, in points.
const BORDER: f32 = 2.0;
/// The round button that keeps the crop, like the composer's send button.
const KEEP: f32 = 36.0;

/// A change asked for by the controls under the picture. It is recorded while
/// the window is drawn and applied afterwards, so the edit is not consumed
/// from inside the closure that borrows it.
#[derive(Clone, Copy)]
enum Change {
    Reset,
    Turn {
        clockwise: bool,
    },
    /// Fork (FORK.md): takes the last line drawn away.
    Undo,
}

/// Fork (FORK.md): the pen's colours, straight RGBA.
const PEN_COLOURS: [[u8; 4]; 6] = [
    [229, 57, 53, 255],
    [253, 216, 53, 255],
    [67, 160, 71, 255],
    [30, 136, 229, 255],
    [255, 255, 255, 255],
    [33, 33, 33, 255],
];

/// Fork (FORK.md): the pen's width on screen, in points, whatever the
/// picture's size; it is kept in the picture's pixels.
const PEN_WIDTH: f32 = 5.0;

/// Fork (FORK.md): where the editor keeps the pen's colour while it draws
/// instead of cropping.
pub(crate) fn pen_id() -> egui::Id {
    egui::Id::unique("picture-editor-pen")
}

/// The cropper's layer.
pub(crate) fn area_id() -> egui::Id {
    egui::Id::unique("picture-editor")
}

/// Where the cropper notes its "Keep this crop" button, which focus enters
/// on when the keys or a screen reader opened it.
pub(crate) fn keep_note_id() -> egui::Id {
    egui::Id::unique("picture-editor-keep")
}

/// Draws the cropper over the whole window and records whatever its controls
/// asked for. The staged picture is left alone until the crop is kept.
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut edit) = app.picture_edit.clone() else {
        return;
    };
    let palette = app.palette;
    let locale = app.locale;
    // Captured before the edit is borrowed mutably, so the closure does not
    // need the whole app.
    let source = edit.source.clone();
    let pasted = pasted_texture(app, ctx, &edit);
    let screen = ctx.content_rect();
    let mut actions = Vec::new();
    let mut change = None;
    // It covers the window, so it keeps the keyboard as the viewer does:
    // Tab walks its own controls, never the chat hidden under it. The
    // pointer already met only the cropper.
    ctx.memory_mut(|memory| {
        memory.set_modal_layer(egui::LayerId::new(egui::Order::Foreground, area_id()));
    });
    egui::Area::new(area_id())
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
            // The window takes the theme's own colour, so the controls on it
            // read in a light theme as in a dark one.
            ui.painter().rect_filled(rect, 0.0, palette.window);
            let room = rect.shrink(MARGIN);
            let top = Rect::from_min_size(room.min, vec2(room.width(), BAR));
            let bottom =
                Rect::from_min_size(pos2(room.min.x, room.max.y - BAR), vec2(room.width(), BAR));
            let (wide, tall) = edit.displayed_size();
            let inner =
                Rect::from_min_max(pos2(room.min.x, top.max.y), pos2(room.max.x, bottom.min.y));
            let picture = fitted(vec2(wide as f32, tall as f32), inner);
            let scale = picture.width() / wide.max(1) as f32;
            if let Some(id) = texture(ui, &source, pasted.as_ref(), picture.size()) {
                paint_turned(ui, id, picture, edit.turns);
            }
            let pen = ui.ctx().data(|data| data.get_temp::<usize>(pen_id()));
            let place = Place {
                picture,
                scale,
                turns: edit.turns,
                width: edit.width,
                height: edit.height,
            };
            if let Some(colour) = pen {
                draw(
                    ui,
                    &mut edit.doodles,
                    place,
                    PEN_COLOURS[colour % PEN_COLOURS.len()],
                );
            }
            paint_doodles(ui, &edit.doodles, place);
            // The region is kept in the picture's pixels, so a drag is turned
            // into pixels before it is applied. While the pen is up the crop
            // stays as it is, its frame still shown.
            let moving = ui.interact(
                to_screen(edit.crop, picture, scale),
                ui.scope_id().with("crop-inside"),
                // `Sense::DRAG` is not focusable: a drag needs the pointer,
                // and a focusable area is a nameless Tab stop. While the pen
                // is down it only hovers, leaving the drag to the pen.
                if pen.is_some() {
                    Sense::hover()
                } else {
                    Sense::DRAG
                },
            );
            if moving.dragged() {
                let delta = moving.drag_delta() / scale;
                edit.crop = edit.crop.drag(
                    CropEdge::Inside,
                    delta.x.round() as i64,
                    delta.y.round() as i64,
                    wide,
                    tall,
                );
            }
            for (edge, at) in handles(to_screen(edit.crop, picture, scale))
                .into_iter()
                .filter(|_| pen.is_none())
            {
                let grip = Rect::from_center_size(at, Vec2::splat(GRIP));
                let response = ui
                    .interact(
                        grip,
                        ui.scope_id().with(("crop-edge", edge as u8)),
                        Sense::DRAG,
                    )
                    .on_hover_cursor(cursor(edge));
                if response.dragged() {
                    let delta = response.drag_delta() / scale;
                    edit.crop = edit.crop.drag(
                        edge,
                        delta.x.round() as i64,
                        delta.y.round() as i64,
                        wide,
                        tall,
                    );
                }
            }
            shade_outside(ui, palette, picture, to_screen(edit.crop, picture, scale));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(top)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    let close = crate::i18n::gettext(locale, "Cancel (Esc)");
                    if theme::icon_button(
                        ui,
                        Icon::X,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &close,
                    )
                    .clicked()
                    {
                        actions.push(Action::CancelPictureEdit);
                    }
                    let keep = crate::i18n::gettext(locale, "Keep this crop");
                    let kept = theme::circle_button(
                        ui,
                        Icon::Check,
                        KEEP,
                        palette.accent,
                        palette.accent_hover,
                        palette.on_accent,
                        &keep,
                    );
                    ui.ctx()
                        .data_mut(|data| data.insert_temp(keep_note_id(), kept.id));
                    if kept.clicked() {
                        actions.push(Action::ApplyPictureEdit);
                    }
                },
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(bottom)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    let reset = crate::i18n::gettext(locale, "Reset");
                    if theme::pill_button(ui, &palette, &reset, false).clicked() {
                        change = Some(Change::Reset);
                    }
                    let right = crate::i18n::gettext(locale, "Turn right");
                    if theme::icon_button(
                        ui,
                        Icon::RotateRight,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &right,
                    )
                    .clicked()
                    {
                        change = Some(Change::Turn { clockwise: true });
                    }
                    let left = crate::i18n::gettext(locale, "Turn left");
                    if theme::icon_button(
                        ui,
                        Icon::RotateLeft,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &left,
                    )
                    .clicked()
                    {
                        change = Some(Change::Turn { clockwise: false });
                    }
                },
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(bottom)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    if pen_controls(ui, palette, pen, !edit.doodles.is_empty()) {
                        change = Some(Change::Undo);
                    }
                },
            );
        });
    match change {
        Some(Change::Reset) => edit = edit.reset(),
        Some(Change::Turn { clockwise }) => edit = edit.turned(clockwise),
        Some(Change::Undo) => {
            edit.doodles.pop();
        }
        None => {}
    }
    app.picture_edit = Some(edit);
    app.actions.extend(actions);
}

/// Fork (FORK.md): where the picture is drawn, to turn a point between the
/// screen and the source picture's own pixels.
#[derive(Clone, Copy)]
struct Place {
    picture: Rect,
    scale: f32,
    turns: u8,
    /// The source's own size, before any turn.
    width: u32,
    height: u32,
}

impl Place {
    /// The source pixel under `pos`, inside the picture.
    fn to_source(self, pos: Pos2) -> [f32; 2] {
        let shown = (pos - self.picture.min) / self.scale;
        let (width, height) = (self.width as f32, self.height as f32);
        let [x, y] = match self.turns % 4 {
            1 => [shown.y, height - shown.x],
            2 => [width - shown.x, height - shown.y],
            3 => [width - shown.y, shown.x],
            _ => [shown.x, shown.y],
        };
        [x.clamp(0.0, width), y.clamp(0.0, height)]
    }

    /// Where a source pixel is drawn on screen.
    fn to_screen(self, point: [f32; 2]) -> Pos2 {
        let (width, height) = (self.width as f32, self.height as f32);
        let [x, y] = point;
        let [shown_x, shown_y] = match self.turns % 4 {
            1 => [height - y, x],
            2 => [width - x, height - y],
            3 => [y, width - x],
            _ => [x, y],
        };
        self.picture.min + vec2(shown_x, shown_y) * self.scale
    }
}

/// Fork (FORK.md): a drag over the picture draws a line in `colour`, kept in
/// the source's pixels.
fn draw(ui: &mut egui::Ui, doodles: &mut Vec<Doodle>, place: Place, colour: [u8; 4]) {
    let canvas = ui
        .interact(place.picture, ui.scope_id().with("doodle"), Sense::DRAG)
        .on_hover_cursor(egui::CursorIcon::Crosshair);
    let Some(pos) = canvas.interact_pointer_pos() else {
        return;
    };
    let here = place.to_source(pos);
    if canvas.drag_started() {
        // The line starts where the button went down, not where the drag
        // was first noticed.
        let start = ui
            .input(|input| input.pointer.press_origin())
            .map_or(here, |origin| place.to_source(origin));
        doodles.push(Doodle {
            color: colour,
            width: PEN_WIDTH / place.scale,
            points: vec![start, here],
        });
    } else if canvas.dragged()
        && let Some(doodle) = doodles.last_mut()
    {
        let far = doodle
            .points
            .last()
            .is_none_or(|last| (last[0] - here[0]).hypot(last[1] - here[1]) * place.scale >= 2.0);
        if far {
            doodle.points.push(here);
        }
    }
}

/// Fork (FORK.md): the lines drawn so far, over the picture.
fn paint_doodles(ui: &egui::Ui, doodles: &[Doodle], place: Place) {
    for doodle in doodles {
        let [red, green, blue, alpha] = doodle.color;
        let colour = Color32::from_rgba_unmultiplied(red, green, blue, alpha);
        let width = doodle.width * place.scale;
        let points: Vec<Pos2> = doodle
            .points
            .iter()
            .map(|point| place.to_screen(*point))
            .collect();
        // Round ends, as the sent picture has.
        for end in [points.first(), points.last()].into_iter().flatten() {
            ui.painter().circle_filled(*end, width / 2.0, colour);
        }
        if points.len() > 1 {
            ui.painter()
                .add(egui::Shape::line(points, Stroke::new(width, colour)));
        }
    }
}

/// Fork (FORK.md): the pen's button, and while it draws its colours and
/// Undo, at the left of the bar under the picture. Answers whether Undo was
/// pressed.
fn pen_controls(
    ui: &mut egui::Ui,
    palette: theme::Palette,
    pen: Option<usize>,
    drawn: bool,
) -> bool {
    let toggle = if pen.is_some() {
        "Stop drawing"
    } else {
        "Draw"
    };
    let colour = if pen.is_some() {
        palette.accent
    } else {
        palette.secondary
    };
    if theme::icon_button(ui, Icon::Pencil, 18.0, colour, palette.text, toggle).clicked() {
        ui.ctx().data_mut(|data| {
            if pen.is_some() {
                data.remove::<usize>(pen_id());
            } else {
                data.insert_temp(pen_id(), 0usize);
            }
        });
    }
    let Some(chosen) = pen else {
        return false;
    };
    ui.add_space(8.0);
    for (index, [red, green, blue, alpha]) in PEN_COLOURS.into_iter().enumerate() {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
        let fill = Color32::from_rgba_unmultiplied(red, green, blue, alpha);
        ui.painter().circle_filled(rect.center(), 9.0, fill);
        ui.painter()
            .circle_stroke(rect.center(), 9.0, Stroke::new(1.0, palette.outline));
        if index == chosen {
            ui.painter()
                .circle_stroke(rect.center(), 11.5, Stroke::new(2.0, palette.accent));
        }
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            ui.ctx().data_mut(|data| data.insert_temp(pen_id(), index));
        }
    }
    ui.add_space(8.0);
    drawn && theme::pill_button(ui, &palette, "Undo", false).clicked()
}

/// The largest rectangle of `shape`'s proportions centred in `room`.
fn fitted(shape: Vec2, room: Rect) -> Rect {
    let scale = (room.width() / shape.x.max(1.0)).min(room.height() / shape.y.max(1.0));
    Rect::from_center_size(room.center(), shape * scale)
}

/// The texture to draw a pasted picture with, built from its buffer when the
/// strip no longer has it. Cropping a pasted picture leaves a file on disk and
/// takes the strip's copy of the pixels with it, so on the second visit the
/// pixels have to come from the buffer the crop was taken from.
fn pasted_texture(
    app: &mut App,
    ctx: &egui::Context,
    edit: &crate::model::PictureEdit,
) -> Option<egui::TextureHandle> {
    if let Some(at) = app.staged_at(edit.target)
        && let Some(Pending::Picture {
            texture: Some(handle),
            ..
        }) = app.pending.get(at).map(|staged| &staged.item)
    {
        return Some(handle.clone());
    }
    let PictureSource::Pasted(rgba) = &edit.source else {
        return None;
    };
    let key = std::sync::Arc::as_ptr(rgba) as usize;
    if let Some((cached, handle)) = &app.picture_texture
        && *cached == key
    {
        return Some(handle.clone());
    }
    let image = pasted_image(rgba, edit.width, edit.height)?;
    let handle = ctx.load_texture(
        format!("edited-picture-{key}"),
        image,
        egui::TextureOptions::LINEAR,
    );
    app.picture_texture = Some((key, handle.clone()));
    Some(handle)
}

/// A pasted buffer as an image to upload, capped the way the strip caps its own
/// copy so a large paste does not meet the GPU's texture limit here.
fn pasted_image(rgba: &[u8], width: u32, height: u32) -> Option<egui::ColorImage> {
    let full = image::RgbaImage::from_raw(width.max(1), height.max(1), rgba.to_vec())?;
    let small = if width > 1024 || height > 1024 {
        let scale = 1024.0 / width.max(height) as f32;
        let (wide, tall) = (
            ((width as f32 * scale) as u32).max(1),
            ((height as f32 * scale) as u32).max(1),
        );
        image::imageops::resize(&full, wide, tall, image::imageops::FilterType::Triangle)
    } else {
        full
    };
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [small.width() as usize, small.height() as usize],
        &small,
    ))
}

/// The picture's texture, once it is ready to draw.
fn texture(
    ui: &mut egui::Ui,
    source: &PictureSource,
    pasted: Option<&egui::TextureHandle>,
    size: Vec2,
) -> Option<egui::TextureId> {
    match source {
        PictureSource::File(path) => {
            let image = widgets::file_image(ui, path);
            match image.load_for_size(ui.ctx(), size) {
                Ok(egui::load::TexturePoll::Ready { texture }) => Some(texture.id),
                _ => None,
            }
        }
        PictureSource::Pasted(_) => pasted.map(egui::TextureHandle::id),
    }
}

/// Which corner of the texture each corner of the picture takes, turned by
/// whole quarter turns clockwise. Read as the picture's own corners, going
/// clockwise from the top left.
fn turned_corners(turns: u8) -> [Pos2; 4] {
    let quarter = usize::from(turns % 4);
    let corners = [
        Pos2::new(0.0, 0.0),
        Pos2::new(1.0, 0.0),
        Pos2::new(1.0, 1.0),
        Pos2::new(0.0, 1.0),
    ];
    [
        corners[(4 - quarter) % 4],
        corners[(5 - quarter) % 4],
        corners[(6 - quarter) % 4],
        corners[(7 - quarter) % 4],
    ]
}

/// Draws the picture into `rect`, turned by whole quarter turns clockwise.
/// The turn is taken out of the texture's own corners, so the pixels are
/// never copied and turning a picture costs nothing.
fn paint_turned(ui: &egui::Ui, texture: egui::TextureId, rect: Rect, turns: u8) {
    let places = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    let mut mesh = egui::epaint::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    for (place, uv) in places.into_iter().zip(turned_corners(turns)) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: place,
            uv,
            color: Color32::WHITE,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Where a crop's edges and corners are on screen.
fn handles(crop: Rect) -> [(CropEdge, Pos2); 8] {
    [
        (CropEdge::TopLeft, crop.left_top()),
        (CropEdge::Top, crop.center_top()),
        (CropEdge::TopRight, crop.right_top()),
        (CropEdge::Right, crop.right_center()),
        (CropEdge::BottomRight, crop.right_bottom()),
        (CropEdge::Bottom, crop.center_bottom()),
        (CropEdge::BottomLeft, crop.left_bottom()),
        (CropEdge::Left, crop.left_center()),
    ]
}

/// The crop's place on screen, given where the picture is drawn.
fn to_screen(crop: PictureCrop, picture: Rect, scale: f32) -> Rect {
    Rect::from_min_size(
        picture.min + vec2(crop.x as f32 * scale, crop.y as f32 * scale),
        vec2(crop.width as f32 * scale, crop.height as f32 * scale),
    )
}

/// The cursor that fits the edge being dragged.
fn cursor(edge: CropEdge) -> egui::CursorIcon {
    match edge {
        CropEdge::Left | CropEdge::Right => egui::CursorIcon::ResizeHorizontal,
        CropEdge::Top | CropEdge::Bottom => egui::CursorIcon::ResizeVertical,
        CropEdge::TopLeft | CropEdge::BottomRight => egui::CursorIcon::ResizeNwSe,
        CropEdge::TopRight | CropEdge::BottomLeft => egui::CursorIcon::ResizeNeSw,
        CropEdge::Inside => egui::CursorIcon::Grab,
    }
}

/// Fades what the crop leaves out toward the window, and marks the crop's
/// border and handles in the theme's accent.
fn shade_outside(ui: &egui::Ui, palette: theme::Palette, picture: Rect, crop: Rect) {
    let shade = palette.window.gamma_multiply(0.7);
    for outside in [
        Rect::from_min_max(picture.min, pos2(picture.max.x, crop.min.y)),
        Rect::from_min_max(pos2(picture.min.x, crop.max.y), picture.max),
        Rect::from_min_max(
            pos2(picture.min.x, crop.min.y),
            pos2(crop.min.x, crop.max.y),
        ),
        Rect::from_min_max(
            pos2(crop.max.x, crop.min.y),
            pos2(picture.max.x, crop.max.y),
        ),
    ] {
        if outside.is_positive() {
            ui.painter().rect_filled(outside, 0.0, shade);
        }
    }
    ui.painter().rect_stroke(
        crop,
        0.0,
        Stroke::new(BORDER, palette.accent),
        StrokeKind::Inside,
    );
    for (_, at) in handles(crop) {
        let handle = Rect::from_center_size(at, Vec2::splat(HANDLE));
        ui.painter().rect_filled(handle, 2.0, palette.accent);
        ui.painter().rect_stroke(
            handle,
            2.0,
            Stroke::new(1.0, palette.on_accent),
            StrokeKind::Inside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_fills_the_room_in_one_direction() {
        let room = Rect::from_min_size(egui::pos2(10.0, 10.0), vec2(1000.0, 500.0));
        let wide = fitted(vec2(1920.0, 1080.0), room);
        assert!((wide.height() - 500.0).abs() < 0.01);
        assert!((wide.width() - 500.0 * 16.0 / 9.0).abs() < 0.01);
        assert_eq!(wide.center(), room.center());
        let tall = fitted(vec2(100.0, 1000.0), room);
        assert!((tall.height() - 500.0).abs() < 0.01 && tall.width() < 60.0);
    }

    #[test]
    fn a_quarter_turn_clockwise_puts_the_top_left_at_the_top_right() {
        assert_eq!(
            turned_corners(1),
            [
                Pos2::new(0.0, 1.0),
                Pos2::new(0.0, 0.0),
                Pos2::new(1.0, 0.0),
                Pos2::new(1.0, 1.0),
            ]
        );
    }

    #[test]
    fn turning_takes_whole_quarters_and_comes_back_round() {
        assert_eq!(
            turned_corners(0),
            [
                Pos2::new(0.0, 0.0),
                Pos2::new(1.0, 0.0),
                Pos2::new(1.0, 1.0),
                Pos2::new(0.0, 1.0),
            ]
        );
        assert_eq!(turned_corners(4), turned_corners(0));
        assert_eq!(turned_corners(7), turned_corners(3));
        // Half a turn puts each corner where the one across from it was.
        assert_eq!(turned_corners(2)[0], Pos2::new(1.0, 1.0));
        assert_eq!(turned_corners(2)[1], Pos2::new(0.0, 1.0));
    }
}
