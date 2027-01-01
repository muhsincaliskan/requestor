use eframe::egui::{Align, Button, Label, Layout, RichText, ScrollArea, TextWrapMode, Ui};
use requestor_core::import::openapi::review::{ApiOutline, DocumentProblem, OutlinedOperation};

use crate::state::{Action, ApiDesign, DesignAction};
use crate::widgets::{aligned_request_title, success_color};

const PROBLEMS_SALT: &str = "api-design-problems";
const OPERATIONS_SALT: &str = "api-design-operations";
const PROBLEMS_SHARE: f32 = 0.4;
const SECTION_GAP: f32 = 12.0;
const NO_PROBLEMS_TEXT: &str = "No problems found";
const EMPTY_TEXT: &str = "The operations of the API appear here as you write.";
const UNTITLED: &str = "Untitled API";

pub fn show(ui: &mut Ui, design: &ApiDesign, actions: &mut Vec<Action>) {
    if let Some(outline) = &design.outline {
        summary(ui, outline);
        ui.add_space(SECTION_GAP);
    }
    problems(ui, design, actions);
    ui.add_space(SECTION_GAP);
    match &design.outline {
        Some(outline) if !outline.operations.is_empty() => {
            operations(ui, &outline.operations, actions)
        }
        _ => {
            ui.weak(EMPTY_TEXT);
        }
    }
}

fn summary(ui: &mut Ui, outline: &ApiOutline) {
    let title = match outline.title.as_str() {
        "" => UNTITLED,
        title => title,
    };
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.weak(&outline.version);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(title).heading()).truncate());
            });
        });
    });
    if let Some(server) = &outline.server {
        ui.add(Label::new(RichText::new(server).weak()).truncate());
    }
}

fn problems(ui: &mut Ui, design: &ApiDesign, actions: &mut Vec<Action>) {
    let found = &design.problems;
    if found.is_empty() {
        if design.outline.is_some() {
            ui.colored_label(success_color(ui), NO_PROBLEMS_TEXT);
        }
        return;
    }
    ui.colored_label(ui.visuals().error_fg_color, counted(found.len(), "problem"));
    ScrollArea::vertical()
        .id_salt(PROBLEMS_SALT)
        .max_height(ui.available_height() * PROBLEMS_SHARE)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for problem in found {
                problem_row(ui, problem, actions);
            }
        });
}

fn problem_row(ui: &mut Ui, problem: &DocumentProblem, actions: &mut Vec<Action>) {
    let line = problem.place.line;
    let text = format!("Line {line}: {}", problem.message);
    let row = Button::new(text)
        .frame_when_inactive(false)
        .wrap_mode(TextWrapMode::Wrap);
    if ui.add(row).clicked() {
        actions.push(DesignAction::Reveal(line).into());
    }
}

fn operations(ui: &mut Ui, listed: &[OutlinedOperation], actions: &mut Vec<Action>) {
    ui.label(RichText::new(counted(listed.len(), "operation")).strong());
    let row_height = ui.spacing().interact_size.y;
    ScrollArea::vertical()
        .id_salt(OPERATIONS_SALT)
        .auto_shrink(false)
        .show_rows(ui, row_height, listed.len(), |ui, rows| {
            for operation in &listed[rows] {
                operation_row(ui, operation, actions);
            }
        });
}

fn operation_row(ui: &mut Ui, operation: &OutlinedOperation, actions: &mut Vec<Action>) {
    let title = aligned_request_title(ui, Some(&operation.method), &operation.path);
    let row = Button::new(title)
        .frame_when_inactive(false)
        .wrap_mode(TextWrapMode::Truncate);
    if ui.add(row).on_hover_text(&operation.name).clicked() {
        actions.push(DesignAction::Reveal(operation.line).into());
    }
}

fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}
