mod add_menu;
mod branch;
mod drag;
mod empty;
mod environments;
mod examples;
mod filter_row;
mod follow;
mod history;
mod menus;
mod nodes;
mod reveal;
mod sort_menu;
mod tree;
mod unsaved;

pub use reveal::reveal_collection;

use eframe::egui::{
    vec2, Align, FontId, Frame, Layout, Margin, Panel, RichText, ScrollArea, TextStyle, Ui,
};

use crate::state::{Action, AppState};
use crate::theme::Weight;
use crate::widgets::{icon_button, Icon};

const TITLE: &str = "Collections";
const NEW_COLLECTION_LABEL: &str = "New collection";
const SCROLL_ID: &str = "sidebar-scroll";
const SECTIONS_ID: &str = "sidebar-sections";
const SECTIONS_SCROLL_ID: &str = "sidebar-sections-scroll";
const SECTIONS_SHARE: f32 = 0.45;
const SECTIONS_MARGIN: i8 = 6;
const SECTION_GAP: f32 = 8.0;
const ROW_GAP: f32 = 2.0;
const ROW_HEIGHT: f32 = 26.0;
const ROW_PADDING: (f32, f32) = (6.0, 3.0);

pub fn show(ui: &mut Ui, state: &mut AppState, actions: &mut Vec<Action>) {
    unsaved::show(ui, state, actions);
    header(ui, actions);
    let filter = if state.workspace.has_requests() {
        filter_row::show(ui, state, actions)
    } else {
        String::new()
    };
    ui.add_space(SECTION_GAP);
    pinned_sections(ui, state, &filter, actions);
    reserve_scroll_bar_space(ui);
    ScrollArea::vertical()
        .id_salt(SCROLL_ID)
        .auto_shrink(false)
        .show(ui, |ui| {
            compact_rows(ui);
            if state.workspace.collections.is_empty() {
                empty::show(ui, actions);
            } else {
                tree::show(ui, state, &filter, actions);
            }
        });
}

fn pinned_sections(ui: &mut Ui, state: &AppState, filter: &str, actions: &mut Vec<Action>) {
    let limit = ui.available_height() * SECTIONS_SHARE;
    Panel::bottom(SECTIONS_ID)
        .frame(Frame::new().inner_margin(Margin {
            top: SECTIONS_MARGIN,
            ..Margin::ZERO
        }))
        .show(ui, |ui| {
            reserve_scroll_bar_space(ui);
            ScrollArea::vertical()
                .id_salt(SECTIONS_SCROLL_ID)
                .max_height(limit)
                .min_scrolled_height(limit)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    compact_rows(ui);
                    environments::show(ui, state, actions);
                    history::show(ui, state, filter, actions);
                });
        });
}

fn reserve_scroll_bar_space(ui: &mut Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating_allocated_width = scroll.bar_width + scroll.bar_inner_margin;
}

fn header(ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.label(section_title(ui, TITLE));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Add, NEW_COLLECTION_LABEL).clicked() {
                actions.push(Action::NewCollection);
            }
            menus::import(ui, actions);
        });
    });
}

fn section_title(ui: &Ui, text: &str) -> RichText {
    let size = TextStyle::Body.resolve(ui.style()).size;
    RichText::new(text).font(FontId::new(size, Weight::SemiBold.family()))
}

fn compact_rows(ui: &mut Ui) {
    let spacing = ui.spacing_mut();
    spacing.item_spacing.y = ROW_GAP;
    spacing.interact_size.y = ROW_HEIGHT;
    spacing.button_padding = vec2(ROW_PADDING.0, ROW_PADDING.1);
}

#[cfg(test)]
mod tests;
