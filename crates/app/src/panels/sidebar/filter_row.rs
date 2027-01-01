use eframe::egui::{pos2, Align, Context, Frame, Id, Layout, Margin, Stroke, TextEdit, Ui};

use super::{follow, sort_menu};
use crate::state::{Action, AppState};
use crate::widgets::variable_text_edit::FIELD_MARGIN;
use crate::widgets::{ghost_button, Icon, ICON_STROKE_WIDTH};

pub(super) const FILTER_ID: &str = "sidebar-filter";
const FIELD_KEY: &str = "field";
const FILTER_HINT: &str = "Filter";
const CLEAR_HINT: &str = "Clear filter";
const LOCATE_HINT: &str = "Show the open request";
const COLLAPSE_HINT: &str = "Collapse all";
const TOOLS_MARGIN: i8 = 1;
const TOOLS_GAP: f32 = 6.0;
const SEARCH_ICON_SPACE: i8 = 18;

pub(super) fn show(ui: &mut Ui, state: &mut AppState, actions: &mut Vec<Action>) -> String {
    let id = Id::new(FILTER_ID);
    let before: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let mut text = before.clone();
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = TOOLS_GAP;
            if tools(ui, state, actions) {
                text.clear();
            }
            if !text.is_empty() && ghost_button(ui, Icon::Close, CLEAR_HINT).clicked() {
                text.clear();
            }
            field(ui, id.with(FIELD_KEY), &mut text);
        });
    });
    if text != before {
        if text.is_empty() {
            follow::scroll_again(ui.ctx());
        }
        ui.data_mut(|data| data.insert_temp(id, text.clone()));
    }
    text.trim().to_string()
}

pub(super) fn clear(ctx: &Context) {
    ctx.data_mut(|data| data.remove::<String>(Id::new(FILTER_ID)));
}

fn tools(ui: &mut Ui, state: &mut AppState, actions: &mut Vec<Action>) -> bool {
    let mut clears_filter = false;
    let inactive = ui.visuals().widgets.inactive;
    Frame::new()
        .fill(inactive.weak_bg_fill)
        .stroke(inactive.bg_stroke)
        .corner_radius(inactive.corner_radius)
        .inner_margin(Margin::same(TOOLS_MARGIN))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if sort_menu::show(ui, &mut state.workspace.settings.interface.sidebar_order) {
                actions.push(Action::SettingsEdited);
            }
            if ghost_button(ui, Icon::CollapseAll, COLLAPSE_HINT).clicked() {
                follow::collapse_all(ui.ctx(), &state.workspace.collections);
                clears_filter = true;
            }
            let has_target = !follow::active_path(state).is_empty();
            let locate = ui.add_enabled_ui(has_target, |ui| {
                ghost_button(ui, Icon::Locate, LOCATE_HINT).clicked()
            });
            if locate.inner {
                follow::locate_again(ui.ctx());
                clears_filter = true;
            }
        });
    clears_filter
}

fn field(ui: &mut Ui, id: Id, text: &mut String) {
    let margin = Margin {
        left: FIELD_MARGIN.left + SEARCH_ICON_SPACE,
        ..FIELD_MARGIN
    };
    let edit = TextEdit::singleline(text)
        .id(id)
        .hint_text(FILTER_HINT)
        .margin(margin)
        .desired_width(f32::INFINITY);
    let rect = ui.add(edit).rect;
    let center = pos2(
        rect.left() + f32::from(SEARCH_ICON_SPACE) / 2.0 + f32::from(FIELD_MARGIN.left) / 2.0,
        rect.center().y,
    );
    let stroke = Stroke::new(ICON_STROKE_WIDTH, ui.visuals().weak_text_color());
    Icon::Search.paint(ui.painter(), center, stroke);
}
