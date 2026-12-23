use eframe::egui::{pos2, Id, Response, Ui};
use requestor_core::environment::Environment;

use super::branch::{self, BranchRow};
use super::menus;
use crate::state::{Action, AppState};
use crate::widgets::{environment_color, list_row, row_button, row_label, Icon};

const SECTION_ID: &str = "sidebar-environments";
const TITLE: &str = "Environments";
const NEW_ENVIRONMENT_LABEL: &str = "New environment";
const EMPTY_TEXT: &str = "No environments yet.";
const ACTIVATE_HINT: &str = "Click to use this environment";
const DEACTIVATE_HINT: &str = "In use. Click to stop using it";
const DOT_RADIUS: f32 = 4.0;
const DOT_INSET: f32 = 10.0;

pub(super) fn show(ui: &mut Ui, state: &AppState, actions: &mut Vec<Action>) {
    let mut add_clicked = false;
    let mut row = BranchRow::section(TITLE);
    if let Some(environment) = state.workspace.active_environment() {
        let dot = environment
            .color()
            .map(|color| environment_color(ui, color));
        row = row.detail(dot, &environment.name);
    }
    branch::show_with_button(
        ui,
        Id::new(SECTION_ID),
        false,
        row,
        |ui, hovered| {
            let button = row_button(ui, Icon::Add, NEW_ENVIRONMENT_LABEL, hovered);
            add_clicked = button.clicked();
            Some(button)
        },
        |ui| rows(ui, state, actions),
    );
    if add_clicked {
        actions.push(Action::NewEnvironment);
    }
}

fn rows(ui: &mut Ui, state: &AppState, actions: &mut Vec<Action>) {
    let active = state.workspace.session.active_environment.as_deref();
    if state.workspace.environments.is_empty() {
        ui.weak(EMPTY_TEXT);
        if ui.link(NEW_ENVIRONMENT_LABEL).clicked() {
            actions.push(Action::NewEnvironment);
        }
    }
    for environment in &state.workspace.environments {
        let Some(id) = environment.id.as_deref() else {
            continue;
        };
        let in_use = active == Some(id);
        let response = ui
            .add(list_row(ui, in_use, row_label(&environment.name)))
            .on_hover_text(if in_use {
                DEACTIVATE_HINT
            } else {
                ACTIVATE_HINT
            });
        if response.clicked() {
            let next = (!in_use).then(|| id.to_string());
            actions.push(Action::SelectEnvironment(next));
        }
        color_dot(ui, &response, environment);
        menus::environment(&response, environment, actions);
    }
}

fn color_dot(ui: &Ui, row: &Response, environment: &Environment) {
    if let Some(color) = environment.color() {
        let center = pos2(row.rect.right() - DOT_INSET, row.rect.center().y);
        ui.painter()
            .circle_filled(center, DOT_RADIUS, environment_color(ui, color));
    }
}
