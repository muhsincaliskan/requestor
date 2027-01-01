use eframe::egui::Context;

use super::{button_row, dialog};
use crate::state::{Action, AppState, DesignAction};
use crate::widgets::action_button;

const DIALOG_ID: &str = "confirm-close-design";
const SAVE_LABEL: &str = "Save";
const DISCARD_LABEL: &str = "Discard changes";
const CANCEL_LABEL: &str = "Cancel";
const UNSAVED_TEXT: &str = "This file has changes that are not saved.";
const CONFLICTED_TEXT: &str =
    "Another program changed this file. Saving replaces its version with yours.";

pub fn show(ctx: &Context, state: &AppState, actions: &mut Vec<Action>) -> bool {
    let Some(design) = &state.design else {
        return false;
    };
    let title = format!("Close \"{}\"?", design.name());
    dialog(ctx, DIALOG_ID, &title, |ui| {
        ui.label(if design.is_conflicted() {
            CONFLICTED_TEXT
        } else {
            UNSAVED_TEXT
        });
        button_row(ui, |ui| {
            if action_button::primary(ui, SAVE_LABEL).clicked() {
                actions.push(DesignAction::SaveAndClose.into());
                return false;
            }
            if ui.button(DISCARD_LABEL).clicked() {
                actions.push(DesignAction::ForceClose.into());
                return false;
            }
            !ui.button(CANCEL_LABEL).clicked()
        })
    })
}
