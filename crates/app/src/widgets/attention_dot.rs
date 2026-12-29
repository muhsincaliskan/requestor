use eframe::egui::{vec2, Response, Ui};

const RADIUS: f32 = 3.0;
const INSET: f32 = 6.0;
const HINT: &str = "Something here needs a look";

pub fn attention_dot(ui: &Ui, tab: &Response) {
    let center = tab.rect.right_top() + vec2(-INSET, INSET);
    ui.painter()
        .circle_filled(center, RADIUS, ui.visuals().warn_fg_color);
    tab.clone().on_hover_text(HINT);
}
