use eframe::egui::{Button, Id, Label, RichText, Ui};
use requestor_core::draft::KeyValueRow;

use crate::widgets::variable_text_edit::{VariableHints, VariableTextEdit};
use crate::widgets::{ghost_button, Icon, ICON_BUTTON_SIZE};

const KEY_HINT: &str = "Key";
const VALUE_HINT: &str = "Value";
const FILE_HINT: &str = "File path";
const CHOOSE_FILE_HINT: &str = "Choose file";
const DESCRIPTION_HINT: &str = "Description";
const TEXT_KIND_LABEL: &str = "Text";
const FILE_KIND_LABEL: &str = "File";
const KIND_BUTTON_WIDTH: f32 = 56.0;

#[derive(Default)]
pub(super) struct ValueOutcome {
    pub changed: bool,
    pub chooses_file: bool,
}

pub(super) fn key_cell(
    ui: &mut Ui,
    row: &mut KeyValueRow,
    width: f32,
    editable: bool,
    hints: &VariableHints,
    id: Id,
) -> bool {
    if !editable {
        let size = [width, ui.spacing().interact_size.y];
        ui.add_sized(
            size,
            Label::new(RichText::new(&row.key).monospace()).truncate(),
        );
        return false;
    }
    VariableTextEdit::new(&mut row.key, hints)
        .hint_text(KEY_HINT)
        .desired_width(width)
        .id(id.with(KEY_HINT))
        .show(ui)
        .changed()
}

pub(super) fn value_cell(
    ui: &mut Ui,
    row: &mut KeyValueRow,
    width: f32,
    files_allowed: bool,
    hints: &VariableHints,
    id: Id,
) -> ValueOutcome {
    let mut outcome = ValueOutcome::default();
    let mut edit_width = width;
    let gap = ui.spacing().item_spacing.x;
    ui.horizontal(|ui| {
        if files_allowed {
            edit_width -= KIND_BUTTON_WIDTH + gap;
            outcome.changed |= kind_toggle(ui, row);
        }
        if row.is_file {
            edit_width -= ICON_BUTTON_SIZE + gap;
        }
        let hint = if row.is_file { FILE_HINT } else { VALUE_HINT };
        outcome.changed |= VariableTextEdit::new(&mut row.value, hints)
            .hint_text(hint)
            .desired_width(edit_width)
            .id(id.with(VALUE_HINT))
            .show(ui)
            .changed();
        outcome.chooses_file =
            row.is_file && ghost_button(ui, Icon::Folder, CHOOSE_FILE_HINT).clicked();
    });
    outcome
}

fn kind_toggle(ui: &mut Ui, row: &mut KeyValueRow) -> bool {
    let label = if row.is_file {
        FILE_KIND_LABEL
    } else {
        TEXT_KIND_LABEL
    };
    let size = [KIND_BUTTON_WIDTH, ui.spacing().interact_size.y];
    let clicked = ui.add_sized(size, Button::new(label)).clicked();
    if clicked {
        row.is_file = !row.is_file;
    }
    clicked
}

pub(super) fn description_cell(ui: &mut Ui, row: &mut KeyValueRow, width: f32, id: Id) -> bool {
    VariableTextEdit::plain(&mut row.description)
        .hint_text(DESCRIPTION_HINT)
        .desired_width(width)
        .id(id.with(DESCRIPTION_HINT))
        .show(ui)
        .changed()
}
