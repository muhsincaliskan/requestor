mod drop_well;
mod review;

use eframe::egui::{Align, Context, Event, FontId, Layout, RichText, TextStyle, Ui};

use super::{modal, TITLE_GAP};
use crate::state::{Action, FolderPurpose, ImportForm};
use crate::theme::Weight;
use crate::widgets::{action_button, ghost_button, Icon};

const DIALOG_ID: &str = "import";
const TITLE: &str = "Import";
const CLOSE_HINT: &str = "Close";
const CHOOSE_FILES_LABEL: &str = "Choose files…";
const OPEN_FOLDER_LABEL: &str = "Open collection folder…";
const MIGRATION_TITLE: &str = "Coming from Postman?";
const MIGRATION_TEXT: &str = "Bring a whole workspace over with an API key.";
const MIGRATION_LABEL: &str = "Connect account…";
const DIALOG_WIDTH: f32 = 544.0;
const SECTION_GAP: f32 = 14.0;

pub fn show(ctx: &Context, form: &mut ImportForm, actions: &mut Vec<Action>) -> bool {
    if form.claims_keyboard() {
        release_focus(ctx);
    }
    actions.extend(pasted(ctx).map(Action::ImportText));
    let shown = modal(ctx, DIALOG_ID).show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH);
        let closed = header(ui);
        ui.add_space(TITLE_GAP);
        let cancelled = if form.review.is_some() {
            review::show(ui, form, actions)
        } else {
            start(ui, form, actions);
            false
        };
        closed || cancelled
    });
    !shown.inner && !shown.should_close()
}

fn release_focus(ctx: &Context) {
    ctx.memory_mut(|memory| {
        if let Some(focused) = memory.focused() {
            memory.surrender_focus(focused);
        }
    });
}

fn pasted(ctx: &Context) -> Option<String> {
    ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            Event::Paste(text) if !text.trim().is_empty() => Some(text.clone()),
            _ => None,
        })
    })
}

fn header(ui: &mut Ui) -> bool {
    ui.horizontal(|ui| {
        ui.heading(TITLE);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ghost_button(ui, Icon::Close, CLOSE_HINT).clicked()
        })
        .inner
    })
    .inner
}

fn start(ui: &mut Ui, form: &ImportForm, actions: &mut Vec<Action>) {
    drop_well::show(ui, form, |ui| {
        if action_button::primary(ui, CHOOSE_FILES_LABEL).clicked() {
            actions.push(Action::ChooseImportFile);
        }
        if ui.button(OPEN_FOLDER_LABEL).clicked() {
            actions.push(Action::ChooseFolder(FolderPurpose::OpenCollection));
        }
    });
    ui.add_space(SECTION_GAP);
    migration_row(ui, actions);
}

fn migration_row(ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        let size = TextStyle::Body.resolve(ui.style()).size;
        let title = FontId::new(size, Weight::SemiBold.family());
        ui.vertical(|ui| {
            ui.label(RichText::new(MIGRATION_TITLE).font(title));
            ui.weak(MIGRATION_TEXT);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(MIGRATION_LABEL).clicked() {
                actions.push(Action::OpenPostmanMigration);
            }
        });
    });
}
