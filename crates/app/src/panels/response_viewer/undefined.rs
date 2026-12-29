use eframe::egui::{Align, Label, Layout, RichText, Ui};

use crate::state::{Action, TabId};

const ONE_UNDEFINED: &str = "Undefined variable:";
const MANY_UNDEFINED: &str = "Undefined variables:";
const ADD_ONE_LABEL: &str = "Add variable";
const ADD_MANY_LABEL: &str = "Add variables";
const NAME_SEPARATOR: &str = ", ";

pub(super) fn show(ui: &mut Ui, tab: TabId, names: &[String], actions: &mut Vec<Action>) {
    let (title, add) = match names {
        [] => return,
        [_] => (ONE_UNDEFINED, ADD_ONE_LABEL),
        _ => (MANY_UNDEFINED, ADD_MANY_LABEL),
    };
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(add).clicked() {
                actions.push(Action::DefineVariables(tab));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = format!("{title} {}", names.join(NAME_SEPARATOR));
                let text = RichText::new(text).color(ui.visuals().warn_fg_color);
                ui.add(Label::new(text).truncate());
            });
        });
    });
    ui.separator();
}
