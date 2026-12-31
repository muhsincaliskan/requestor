mod editor;
mod javascript;
mod problems;

use eframe::egui::{Align, Layout, Ui};
use requestor_core::script::Phase;

use crate::state::{RequestTab, ScriptView};
use crate::widgets::attention_dot;
use crate::widgets::capsule::Capsule;
use crate::widgets::variable_text_edit::VariableHints;

const PHASES: [(Phase, &str); 2] = [
    (Phase::BeforeRequest, "Before request"),
    (Phase::AfterResponse, "After response"),
];
const VIEWS: [(ScriptView, &str); 2] = [
    (ScriptView::Script, "Script"),
    (ScriptView::JavaScript, "JavaScript"),
];

pub fn show(ui: &mut Ui, open: &mut RequestTab, hints: &VariableHints) -> bool {
    header(ui, open);
    ui.add_space(ui.spacing().item_spacing.y);
    let pane = &mut open.script_pane;
    let draft = open.draft.scripts.of_phase_mut(pane.phase);
    match pane.view {
        ScriptView::Script => editor::show(ui, pane, draft, hints),
        ScriptView::JavaScript => javascript::show(ui, pane, draft),
    }
}

fn header(ui: &mut Ui, open: &mut RequestTab) {
    ui.horizontal(|ui| {
        for (phase, label) in PHASES {
            let draft = open.draft.scripts.of_phase_mut(phase);
            let has_problems = draft.has_problems();
            let tab = ui.selectable_label(open.script_pane.phase == phase, label);
            if has_problems {
                attention_dot(ui, &tab);
            }
            if tab.clicked() {
                open.script_pane.select_phase(phase);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut view = open.script_pane.view;
            if ui.add(Capsule::new(&mut view, VIEWS)).changed() {
                open.script_pane.select_view(view);
            }
        });
    });
}
