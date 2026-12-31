use eframe::egui::Context;

use super::{button_row, dialog};
use crate::state::{Action, AppState, Exchange, TabId};
use crate::widgets::action_button;

const DIALOG_ID: &str = "confirm-unconverted-script";
const SEND_LABEL: &str = "Send without the script";
const CANCEL_LABEL: &str = "Don't send";
const HINT: &str =
    "Sending now ignores this script, so a request it was meant to stop may change real data.";

pub fn show(ctx: &Context, state: &AppState, tab: TabId, actions: &mut Vec<Action>) -> bool {
    let Some(open) = state.tab(tab) else {
        return false;
    };
    let Exchange::Failed(failure) = &open.exchange else {
        return false;
    };
    let title = format!("\"{}\" was not sent", open.draft.name);
    dialog(ctx, DIALOG_ID, &title, |ui| {
        ui.label(&failure.advice);
        ui.weak(HINT);
        button_row(ui, |ui| {
            if action_button::destructive(ui, SEND_LABEL).clicked() {
                actions.push(Action::SendDespiteScript(tab));
                return false;
            }
            !ui.button(CANCEL_LABEL).clicked()
        })
    })
}
