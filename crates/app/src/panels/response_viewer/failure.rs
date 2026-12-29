use eframe::egui::{CollapsingHeader, Label, RichText, Ui};

use crate::failure::SendFailure;

const DETAIL_LABEL: &str = "Technical details";
const TOP_GAP: f32 = 8.0;

pub(super) fn show(ui: &mut Ui, failure: &SendFailure) {
    ui.add_space(TOP_GAP);
    let headline = RichText::new(&failure.headline)
        .heading()
        .color(ui.visuals().error_fg_color);
    ui.add(Label::new(headline).selectable(true));
    explanation(ui, failure);
}

pub(super) fn explanation(ui: &mut Ui, failure: &SendFailure) {
    if !failure.advice.is_empty() {
        ui.add(Label::new(&failure.advice).wrap().selectable(true));
    }
    if let Some(detail) = &failure.detail {
        ui.add_space(TOP_GAP);
        CollapsingHeader::new(DETAIL_LABEL).show(ui, |ui| {
            let text = RichText::new(detail).monospace().weak();
            ui.add(Label::new(text).wrap().selectable(true));
        });
    }
}
