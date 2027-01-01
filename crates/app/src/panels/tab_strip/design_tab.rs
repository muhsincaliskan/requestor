use eframe::egui::{vec2, Atom, Button, Id, Ui};

use super::{close_slot, CLOSE_ITEM, SAVE_ITEM};
use crate::state::{Action, ApiDesign, DesignAction};
use crate::widgets::ICON_BUTTON_SIZE;

const TAB_ID: &str = "api-design-tab";
const CLOSE_SLOT_ID: &str = "api-design-close-slot";

pub fn show(ui: &mut Ui, design: &ApiDesign, active: bool, actions: &mut Vec<Action>) {
    ui.push_id(TAB_ID, |ui| tab(ui, design, active, actions));
}

fn tab(ui: &mut Ui, design: &ApiDesign, active: bool, actions: &mut Vec<Action>) {
    let slot_id = Id::new(CLOSE_SLOT_ID);
    let slot = Atom::custom(slot_id, vec2(ICON_BUTTON_SIZE, ICON_BUTTON_SIZE));
    let laid_out = Button::selectable(active, (design.name(), slot))
        .frame_when_inactive(true)
        .atom_ui(ui);
    let button = laid_out
        .response
        .clone()
        .on_hover_text(design.path().display().to_string());
    if button.clicked() {
        actions.push(DesignAction::Show.into());
    }
    let closed = laid_out
        .rect(slot_id)
        .is_some_and(|slot| close_slot(ui, &button, slot, design.is_unsaved(), active));
    if button.middle_clicked() || closed {
        actions.push(DesignAction::Close.into());
    }
    button.context_menu(|ui| {
        for (label, action) in [
            (SAVE_ITEM, DesignAction::Save),
            (CLOSE_ITEM, DesignAction::Close),
        ] {
            if ui.button(label).clicked() {
                actions.push(action.into());
                ui.close();
            }
        }
    });
}
