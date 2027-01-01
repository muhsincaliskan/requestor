use std::time::Duration;

use eframe::egui::{
    vec2, Align, Align2, Area, Color32, Context, FontId, Frame, Id, Label, Layout, Margin, Order,
    RichText, Sense, Stroke, TextStyle, Ui, Vec2,
};

use super::sidebar;
use crate::state::{Action, AppState, ImportReceipt, Overlay, ReceiptTone};
use crate::theme::Weight;
use crate::widgets::{ghost_button, success_color, Icon, ICON_BUTTON_SIZE, ICON_STROKE_WIDTH};

const TOAST_ID: &str = "import-toast";
const WIDTH: f32 = 360.0;
const BOTTOM_OFFSET: Vec2 = vec2(-16.0, -52.0);
const BESIDE_DIALOG_OFFSET: Vec2 = vec2(-16.0, 60.0);
const BUTTON_GAP: f32 = 4.0;
const HOVER_REFRESH_SECONDS: f64 = 1.0;
const MARGIN: i8 = 12;
const SHOW_LABEL: &str = "Show";
const UNDO_LABEL: &str = "Undo";
const DISMISS_HINT: &str = "Dismiss";

pub fn show(ctx: &Context, state: &mut AppState, now: f64, actions: &mut Vec<Action>) {
    let Some(toast) = &mut state.import_toast else {
        return;
    };
    let Some(wait) = toast.expires_in(now) else {
        state.import_toast = None;
        return;
    };
    let mut shows_collection = false;
    let can_show = state.workspace.settings.interface.show_sidebar
        && matches!(state.overlay, None | Some(Overlay::PostmanMigration));
    let (corner, offset) = match state.overlay {
        Some(_) => (Align2::RIGHT_TOP, BESIDE_DIALOG_OFFSET),
        None => (Align2::RIGHT_BOTTOM, BOTTOM_OFFSET),
    };
    let area = Area::new(Id::new(TOAST_ID))
        .order(Order::Tooltip)
        .anchor(corner, offset)
        .show(ctx, |ui| {
            Frame::popup(ui.style())
                .inner_margin(Margin::same(MARGIN))
                .show(ui, |ui| {
                    ui.set_width(WIDTH);
                    shows_collection = contents(ui, &toast.receipt, can_show, actions);
                });
        });
    let hovered = area.response.contains_pointer();
    if hovered {
        toast.keep_open(now);
    }
    if shows_collection {
        let collection = toast
            .receipt
            .first_collection_id()
            .and_then(|id| state.workspace.collection(id));
        if let Some(collection) = collection {
            sidebar::reveal_collection(ctx, collection);
        }
        state.overlay = None;
        actions.push(Action::DismissImportToast);
    }
    let wait = if hovered { HOVER_REFRESH_SECONDS } else { wait };
    ctx.request_repaint_after(Duration::from_secs_f64(wait));
}

fn contents(
    ui: &mut Ui,
    receipt: &ImportReceipt,
    can_show: bool,
    actions: &mut Vec<Action>,
) -> bool {
    let mut shows_collection = false;
    ui.horizontal_top(|ui| {
        tone_icon(ui, receipt.tone());
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ghost_button(ui, Icon::Close, DISMISS_HINT).clicked() {
                actions.push(Action::DismissImportToast);
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.add(Label::new(title(ui, receipt.title())).wrap());
                for line in receipt.details() {
                    ui.add(Label::new(RichText::new(line).weak()).wrap());
                }
                shows_collection = buttons(ui, receipt, can_show, actions);
            });
        });
    });
    shows_collection
}

fn title(ui: &Ui, text: String) -> RichText {
    let size = TextStyle::Body.resolve(ui.style()).size;
    RichText::new(text).font(FontId::new(size, Weight::SemiBold.family()))
}

fn buttons(
    ui: &mut Ui,
    receipt: &ImportReceipt,
    can_show: bool,
    actions: &mut Vec<Action>,
) -> bool {
    if !receipt.can_undo() {
        return false;
    }
    ui.add_space(BUTTON_GAP);
    ui.horizontal(|ui| {
        let can_show = can_show && receipt.first_collection_id().is_some();
        let shows_collection = can_show && ui.button(SHOW_LABEL).clicked();
        if ui.button(UNDO_LABEL).clicked() {
            actions.push(Action::UndoImport);
        }
        shows_collection
    })
    .inner
}

fn tone_icon(ui: &mut Ui, tone: ReceiptTone) {
    let (icon, color): (Icon, Color32) = match tone {
        ReceiptTone::Success => (Icon::Check, success_color(ui)),
        ReceiptTone::Repeated => (Icon::Copy, ui.visuals().warn_fg_color),
        ReceiptTone::Problem => (Icon::Alert, ui.visuals().error_fg_color),
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(ICON_BUTTON_SIZE), Sense::hover());
    icon.paint(
        ui.painter(),
        rect.center(),
        Stroke::new(ICON_STROKE_WIDTH, color),
    );
}
