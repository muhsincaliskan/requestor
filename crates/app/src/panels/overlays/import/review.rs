use eframe::egui::{
    vec2, Align, FontId, Frame, Key, Label, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    Ui, Vec2,
};

use super::super::button_row;
use crate::state::{Action, ImportForm, ImportReview, ReviewEntry, ReviewKind};
use crate::theme::Weight;
use crate::widgets::{
    action_button, aligned_request_title, Icon, ICON_BUTTON_SIZE, ICON_STROKE_WIDTH,
};

const LIST_ID: &str = "import-review";
const LIST_HEIGHT: f32 = 260.0;
const PROBLEMS_ID: &str = "import-review-problems";
const PROBLEMS_HEIGHT: f32 = 90.0;
const CARD_MARGIN: i8 = 14;
const NAME_SIZE: f32 = 15.0;
const OUTLINE_INDENT: f32 = 18.0;
const OUTLINE_GAP: f32 = 2.0;
const ENTRY_GAP: f32 = 8.0;
const NOTHING_FOUND: &str = "None of these could be imported.";
const START_OVER_LABEL: &str = "Choose something else";
const CANCEL_LABEL: &str = "Cancel";
const IMPORT_LABEL: &str = "Import";
const IMPORT_COPY_LABEL: &str = "Import a copy";
const OPEN_LABEL: &str = "Open";

pub fn show(ui: &mut Ui, form: &mut ImportForm, actions: &mut Vec<Action>) -> bool {
    let Some(review) = &form.review else {
        return false;
    };
    if review.is_empty() {
        ui.label(NOTHING_FOUND);
    } else {
        card(ui, review);
    }
    repeated_note(ui, review);
    problems(ui, review);
    if let Some(error) = &form.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let label = confirm_label(review);
    let can_confirm = !review.is_empty();
    let mut starts_over = false;
    let cancelled = button_row(ui, |ui| {
        if can_confirm && (action_button::primary(ui, label).clicked() || enter_pressed(ui)) {
            actions.push(Action::ConfirmImport);
        }
        let cancelled = ui.button(CANCEL_LABEL).clicked();
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            starts_over = ui.button(START_OVER_LABEL).clicked();
        });
        cancelled
    });
    if starts_over {
        form.start_over();
    }
    cancelled
}

fn enter_pressed(ui: &Ui) -> bool {
    ui.memory(|memory| memory.focused().is_none())
        && ui.input(|input| input.key_pressed(Key::Enter))
}

fn confirm_label(review: &ImportReview) -> &'static str {
    if review.opens_only_requests() {
        OPEN_LABEL
    } else if review.entries.len() == 1 && !review.repeated_names().is_empty() {
        IMPORT_COPY_LABEL
    } else {
        IMPORT_LABEL
    }
}

fn card(ui: &mut Ui, review: &ImportReview) {
    let visuals = ui.visuals();
    Frame::new()
        .fill(visuals.extreme_bg_color)
        .stroke(visuals.window_stroke)
        .corner_radius(visuals.menu_corner_radius)
        .inner_margin(Margin::same(CARD_MARGIN))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(LIST_ID)
                .max_height(LIST_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (index, entry) in review.entries.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(ENTRY_GAP);
                        }
                        entry_header(ui, entry);
                    }
                    if let [entry] = review.entries.as_slice() {
                        outline(ui, entry);
                    }
                });
        });
}

fn entry_header(ui: &mut Ui, entry: &ReviewEntry) {
    ui.horizontal(|ui| {
        paint_icon(ui, entry_icon(entry.kind), ui.visuals().text_color());
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let font = FontId::new(NAME_SIZE, Weight::SemiBold.family());
            ui.add(Label::new(RichText::new(&entry.name).font(font)).truncate());
            ui.weak(&entry.contents);
        });
    });
}

fn entry_icon(kind: ReviewKind) -> Icon {
    match kind {
        ReviewKind::Collection => Icon::Collection,
        ReviewKind::Environment => Icon::Eye,
        ReviewKind::Request => Icon::Next,
    }
}

fn outline(ui: &mut Ui, entry: &ReviewEntry) {
    if entry.outline.is_empty() {
        return;
    }
    ui.add_space(ENTRY_GAP);
    ui.spacing_mut().item_spacing.y = OUTLINE_GAP;
    ui.spacing_mut().interact_size.y = ICON_BUTTON_SIZE;
    for row in &entry.outline {
        ui.horizontal(|ui| {
            ui.add_space(OUTLINE_INDENT * row.depth as f32);
            if row.method.is_none() {
                paint_icon(ui, Icon::Folder, ui.visuals().weak_text_color());
                ui.label(&row.name);
            } else {
                let title = aligned_request_title(ui, row.method.as_deref(), &row.name);
                ui.add(Label::new(title).truncate());
            }
        });
    }
    if let Some(text) = entry.hidden_text() {
        ui.weak(text);
    }
}

fn repeated_note(ui: &mut Ui, review: &ImportReview) {
    let names = review.repeated_names();
    let text = match (names.as_slice(), review.entries.len()) {
        ([], _) => return,
        ([name], 1) => format!(
            "You already have {name}. This adds a second copy and leaves the first one as it is."
        ),
        ([name], _) => format!("You already have {name}. It will be added as a second copy."),
        (names, _) => format!(
            "You already have {} of these. They will be added as second copies.",
            names.len()
        ),
    };
    ui.add_space(ENTRY_GAP);
    let color = ui.visuals().warn_fg_color;
    ui.horizontal(|ui| {
        paint_icon(ui, Icon::Copy, color);
        ui.add(Label::new(RichText::new(text).color(color)).wrap());
    });
}

fn problems(ui: &mut Ui, review: &ImportReview) {
    let report = &review.report;
    if report.failures.is_empty() && report.warnings.is_empty() {
        return;
    }
    ui.add_space(ENTRY_GAP);
    ScrollArea::vertical()
        .id_salt(PROBLEMS_ID)
        .max_height(PROBLEMS_HEIGHT)
        .show(ui, |ui| {
            for failure in &report.failures {
                let text = format!("Cannot import {}: {}", failure.source, failure.reason);
                ui.colored_label(ui.visuals().error_fg_color, text);
            }
            for warning in &report.warnings {
                ui.colored_label(ui.visuals().warn_fg_color, warning);
            }
        });
}

fn paint_icon(ui: &mut Ui, icon: Icon, color: eframe::egui::Color32) {
    let size: Vec2 = vec2(ICON_BUTTON_SIZE, ICON_BUTTON_SIZE);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let stroke = Stroke::new(ICON_STROKE_WIDTH, color);
    icon.paint(ui.painter(), rect.center(), stroke);
}
