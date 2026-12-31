use eframe::egui::{Popup, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use super::icons::{Icon, ICON_STROKE_WIDTH};

pub const ICON_BUTTON_SIZE: f32 = 24.0;
const HOVER_INSET: f32 = 2.0;
const SHOW_HINT: &str = "Show value";
const HIDE_HINT: &str = "Hide value";

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Framed,
    Ghost,
}

pub fn icon_button(ui: &mut Ui, icon: Icon, hint: &str) -> Response {
    let size = ICON_BUTTON_SIZE.max(ui.spacing().interact_size.y);
    let response = allocate(ui, size);
    paint(ui, &response, icon, Look::Framed);
    response.on_hover_text(hint)
}

pub fn ghost_button(ui: &mut Ui, icon: Icon, hint: &str) -> Response {
    let response = allocate(ui, ICON_BUTTON_SIZE);
    paint(ui, &response, icon, Look::Ghost);
    response.on_hover_text(hint)
}

pub fn row_button(ui: &mut Ui, icon: Icon, hint: &str, row_hovered: bool) -> Response {
    let response = allocate(ui, ICON_BUTTON_SIZE);
    if shows_row_button(ui, &response, row_hovered) {
        paint(ui, &response, icon, Look::Ghost);
    }
    response.on_hover_text(hint)
}

pub fn shows_row_button(ui: &Ui, button: &Response, row_hovered: bool) -> bool {
    row_hovered
        || button.has_focus()
        || Popup::is_id_open(ui.ctx(), Popup::default_response_id(button))
}

pub fn eye_button(ui: &mut Ui, revealed: bool) -> Response {
    let (icon, hint) = if revealed {
        (Icon::EyeOff, HIDE_HINT)
    } else {
        (Icon::Eye, SHOW_HINT)
    };
    ghost_button(ui, icon, hint)
}

fn allocate(ui: &mut Ui, size: f32) -> Response {
    ui.allocate_exact_size(Vec2::splat(size), Sense::click()).1
}

fn paint(ui: &Ui, response: &Response, icon: Icon, look: Look) {
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let visuals = ui.style().interact(response);
    let active = response.hovered() || response.is_pointer_button_down_on();
    match (look, active) {
        (Look::Framed, _) => {
            let fill = if active {
                visuals.bg_fill
            } else {
                visuals.weak_bg_fill
            };
            ui.painter().rect(
                rect,
                visuals.corner_radius,
                fill,
                visuals.bg_stroke,
                StrokeKind::Inside,
            );
        }
        (Look::Ghost, true) => {
            ui.painter().rect_filled(
                rect.shrink(HOVER_INSET),
                visuals.corner_radius,
                visuals.bg_fill,
            );
        }
        (Look::Ghost, false) => {}
    }
    let stroke = Stroke::new(ICON_STROKE_WIDTH, visuals.fg_stroke.color);
    icon.paint(ui.painter(), rect.center(), stroke);
}
