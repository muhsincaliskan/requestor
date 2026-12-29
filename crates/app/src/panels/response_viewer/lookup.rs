use eframe::egui::{Key, KeyboardShortcut, Modifiers, RichText, TextEdit, Ui};
use requestor_core::response::ResponseFormat;

use crate::response::ResponseView;
use crate::widgets::variable_text_edit::FIELD_MARGIN;
use crate::widgets::{icon_button, Icon};

const FIELD_SALT: &str = "response-lookup";
const FIND_HINT: &str = "Find";
const FIND_OR_FILTER_HINT: &str = "Find, or filter: $.items[*].id";
const FIELD_WIDTH: f32 = 260.0;
const PREVIOUS_HINT: &str = "Previous match";
const NEXT_HINT: &str = "Next match";
const NO_MATCHES: &str = "No matches";
const NOT_IN_TREE: &str = "Find works in Pretty and Raw";
const NOT_JSON_TEXT: &str = "Not valid JSON";
const ONE_RESULT: &str = "1 result";
const RESULTS_SUFFIX: &str = "results";
const LINES_SUFFIX: &str = "lines";
const FIND_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);

pub fn show(ui: &mut Ui, view: &mut ResponseView, tree: bool) {
    if view.format == ResponseFormat::Binary {
        return;
    }
    if view.is_filtering_by_path() {
        filter_outcome(ui, view);
    } else if tree {
        tree_outcome(ui, view);
    } else {
        find_outcome(ui, view);
    }
    field(ui, view);
}

fn field(ui: &mut Ui, view: &mut ResponseView) {
    let mut text = view.lookup_text().to_string();
    let hint = if view.is_inspectable() {
        FIND_OR_FILTER_HINT
    } else {
        FIND_HINT
    };
    let width = FIELD_WIDTH.min(ui.available_width());
    let field = ui.add(
        TextEdit::singleline(&mut text)
            .id(ui.id().with(FIELD_SALT))
            .hint_text(hint)
            .margin(FIELD_MARGIN)
            .desired_width(width),
    );
    if field.changed() {
        view.look_up(text);
    }
    if ui.input_mut(|input| input.consume_shortcut(&FIND_SHORTCUT)) {
        field.request_focus();
    }
    let field = field.on_hover_text(ui.ctx().format_shortcut(&FIND_SHORTCUT));
    if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
        let forward = !ui.input(|input| input.modifiers.shift);
        view.searched_display().search.step(forward);
        field.request_focus();
    }
}

fn find_outcome(ui: &mut Ui, view: &mut ResponseView) {
    let display = view.searched_display();
    let Some((current, count)) = display.search.position() else {
        ui.weak(format!("{} {LINES_SUFFIX}", display.buffer.row_count()));
        return;
    };
    if icon_button(ui, Icon::Next, NEXT_HINT).clicked() {
        display.search.step(true);
    }
    if icon_button(ui, Icon::Previous, PREVIOUS_HINT).clicked() {
        display.search.step(false);
    }
    ui.weak(match count {
        0 => NO_MATCHES.to_string(),
        count => format!("{current}/{count}"),
    });
}

fn tree_outcome(ui: &mut Ui, view: &ResponseView) {
    if !view.lookup_text().is_empty() {
        ui.weak(NOT_IN_TREE);
    }
}

fn filter_outcome(ui: &mut Ui, view: &mut ResponseView) {
    if let Some(error) = view.inspection().error() {
        ui.label(RichText::new(error.to_string()).color(ui.visuals().error_fg_color));
        return;
    }
    ui.weak(match view.filter_result_count() {
        Some(1) => ONE_RESULT.to_string(),
        Some(count) => format!("{count} {RESULTS_SUFFIX}"),
        None => NOT_JSON_TEXT.to_string(),
    });
}
