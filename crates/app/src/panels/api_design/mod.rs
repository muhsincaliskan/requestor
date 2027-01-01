mod editor;
mod preview;

use eframe::egui::{Align, CentralPanel, Context, Event, Frame, Layout, Panel, Ui};

use crate::state::{Action, ApiDesign, DesignAction};
use crate::widgets::action_button;

pub use editor::forget;

const HEADER_ID: &str = "api-design-header";
const PREVIEW_ID: &str = "api-design-preview";
const PREVIEW_WIDTH: f32 = 360.0;
const PREVIEW_MIN_WIDTH: f32 = 240.0;
const PREVIEW_MARGIN: i8 = 14;
const CREATE_COLLECTION_LABEL: &str = "Create collection";
const SAVE_LABEL: &str = "Save";
const RELOAD_LABEL: &str = "Use the file";
const OVERWRITE_LABEL: &str = "Keep mine";
const CONFLICT_TEXT: &str = "Another program changed this file.";

pub fn show(ui: &mut Ui, design: &mut ApiDesign, autosave: bool, actions: &mut Vec<Action>) {
    if regained_focus(ui.ctx()) {
        actions.push(DesignAction::FollowDisk.into());
    }
    Panel::top(HEADER_ID)
        .frame(super::content_frame(ui))
        .show(ui, |ui| header(ui, design, autosave, actions));
    Panel::right(PREVIEW_ID)
        .frame(Frame::new().inner_margin(PREVIEW_MARGIN))
        .resizable(true)
        .default_size(PREVIEW_WIDTH)
        .min_size(PREVIEW_MIN_WIDTH)
        .show(ui, |ui| preview::show(ui, design, actions));
    CentralPanel::default()
        .frame(Frame::new())
        .show(ui, |ui| editor::show(ui, design, actions));
}

fn regained_focus(ctx: &Context) -> bool {
    ctx.input(|input| input.events.contains(&Event::WindowFocused(true)))
}

fn header(ui: &mut Ui, design: &ApiDesign, autosave: bool, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        if design.is_conflicted() {
            conflict(ui, actions);
        } else {
            ui.weak(design.path().display().to_string());
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let create = ui.add_enabled_ui(design.can_become_collection(), |ui| {
                action_button::primary(ui, CREATE_COLLECTION_LABEL)
            });
            if create.inner.clicked() {
                actions.push(DesignAction::CreateCollection.into());
            }
            let waits_for_save = design.is_unsaved() && !autosave && !design.is_conflicted();
            if waits_for_save && ui.button(SAVE_LABEL).clicked() {
                actions.push(DesignAction::Save.into());
            }
        });
    });
}

fn conflict(ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.colored_label(ui.visuals().warn_fg_color, CONFLICT_TEXT);
    for (label, action) in [
        (RELOAD_LABEL, DesignAction::Reload),
        (OVERWRITE_LABEL, DesignAction::Overwrite),
    ] {
        if ui.button(label).clicked() {
            actions.push(action.into());
        }
    }
}
