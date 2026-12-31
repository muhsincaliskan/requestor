mod cells;
#[cfg(test)]
mod tests;

use eframe::egui::{Checkbox, Id, Ui};
use requestor_core::draft::KeyValueRow;

use super::variable_text_edit::VariableHints;
use super::{ghost_button, Icon};
use cells::{description_cell, key_cell, value_cell};

const DELETE_HINT: &str = "Delete row";
const GRID_SALT: &str = "grid";
const PENDING_SALT: &str = "pending";
const CHECKBOX_COLUMN_WIDTH: f32 = 22.0;
const DELETE_COLUMN_WIDTH: f32 = 26.0;
const COLUMN_SPACING: f32 = 6.0;
const COLUMN_COUNT: usize = 5;
const MIN_TEXT_WIDTH: f32 = 90.0;
const KEY_SHARE: f32 = 0.28;
const VALUE_SHARE: f32 = 0.42;
const DESCRIPTION_SHARE: f32 = 0.30;

pub struct KeyValueTable<'a> {
    rows: &'a mut Vec<KeyValueRow>,
    hints: &'a VariableHints,
    id: Id,
    keys_editable: bool,
    rows_addable: bool,
    chosen_file: Option<&'a mut Option<usize>>,
}

struct ColumnWidths {
    key: f32,
    value: f32,
    description: f32,
}

#[derive(Default)]
struct RowOutcome {
    changed: bool,
    delete: bool,
}

impl ColumnWidths {
    fn fit(available: f32) -> Self {
        let fixed =
            CHECKBOX_COLUMN_WIDTH + DELETE_COLUMN_WIDTH + COLUMN_SPACING * (COLUMN_COUNT as f32);
        let flexible = (available - fixed).max(MIN_TEXT_WIDTH * 3.0);
        ColumnWidths {
            key: flexible * KEY_SHARE,
            value: flexible * VALUE_SHARE,
            description: flexible * DESCRIPTION_SHARE,
        }
    }
}

impl<'a> KeyValueTable<'a> {
    pub fn new(rows: &'a mut Vec<KeyValueRow>, hints: &'a VariableHints, id_salt: &str) -> Self {
        KeyValueTable {
            rows,
            hints,
            id: Id::new(id_salt),
            keys_editable: true,
            rows_addable: true,
            chosen_file: None,
        }
    }

    pub fn fixed_keys(mut self) -> Self {
        self.keys_editable = false;
        self.rows_addable = false;
        self
    }

    pub fn with_files(mut self, chosen_file: &'a mut Option<usize>) -> Self {
        self.chosen_file = Some(chosen_file);
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> bool {
        self.id = ui.id().with(self.id);
        let widths = ColumnWidths::fit(ui.available_width());
        let mut changed = false;
        let mut removed = None;
        ui.push_id(self.id.with(GRID_SALT), |ui| {
            ui.spacing_mut().item_spacing.x = COLUMN_SPACING;
            changed |= self.show_rows(ui, &widths, &mut removed);
            changed |= self.show_pending(ui, &widths);
        });
        if let Some(index) = removed {
            self.rows.remove(index);
            changed = true;
        }
        changed
    }

    fn show_rows(
        &mut self,
        ui: &mut Ui,
        widths: &ColumnWidths,
        removed: &mut Option<usize>,
    ) -> bool {
        let mut changed = false;
        for index in 0..self.rows.len() {
            let outcome = self.show_row(ui, widths, index, None);
            changed |= outcome.changed;
            if outcome.delete {
                *removed = Some(index);
            }
        }
        changed
    }

    fn show_pending(&mut self, ui: &mut Ui, widths: &ColumnWidths) -> bool {
        if !self.rows_addable {
            return false;
        }
        let pending_id = self.id.with(PENDING_SALT);
        let pending: KeyValueRow = ui
            .data(|data| data.get_temp(pending_id))
            .unwrap_or_default();
        let mut pending = Some(pending);
        let index = self.rows.len();
        let outcome = self.show_row(ui, widths, index, pending.as_mut());
        let kept = match pending.take() {
            Some(row) if outcome.changed => row.commit_into(self.rows),
            other => other,
        };
        let committed = outcome.changed && kept.is_none();
        ui.data_mut(|data| data.insert_temp(pending_id, kept.unwrap_or_default()));
        committed
    }

    fn show_row(
        &mut self,
        ui: &mut Ui,
        widths: &ColumnWidths,
        index: usize,
        pending: Option<&mut KeyValueRow>,
    ) -> RowOutcome {
        let is_pending = pending.is_some();
        let hints = self.hints;
        let (keys_editable, id) = (self.keys_editable, self.id);
        let files_allowed = self.chosen_file.is_some();
        let row = match pending {
            Some(row) => row,
            None => &mut self.rows[index],
        };
        let deletable = self.rows_addable && !is_pending;
        let mut outcome = RowOutcome::default();
        let mut choosing = false;
        ui.horizontal(|ui| {
            outcome.changed |= ui.add(Checkbox::without_text(&mut row.enabled)).changed();
            outcome.changed |= key_cell(ui, row, widths.key, keys_editable, hints, id.with(index));
            let value = value_cell(ui, row, widths.value, files_allowed, hints, id.with(index));
            outcome.changed |= value.changed;
            choosing = value.chooses_file;
            outcome.changed |= description_cell(ui, row, widths.description, id.with(index));
            outcome.delete = deletable && ghost_button(ui, Icon::Close, DELETE_HINT).clicked();
        });
        if let Some(chosen) = self.chosen_file.as_deref_mut().filter(|_| choosing) {
            *chosen = Some(index);
        }
        outcome
    }
}
