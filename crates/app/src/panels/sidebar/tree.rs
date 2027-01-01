use std::path::Path;

use eframe::egui::{Align, Id, Response, Sense, Ui};
use requestor_core::collection::{Collection, Item};
use requestor_core::workspace::SidebarOrder;

use super::branch::{self, BranchRow};
use super::drag::{self, DropSlot};
use super::{add_menu, examples, follow, menus, nodes, reveal};
use crate::state::{Action, AppState, ItemBinding};
use crate::widgets::{aligned_request_title, list_row, row_label, UNSAVED_MARK};

const NO_MATCH_TEXT: &str = "No requests match the filter.";
const SAVED_IN_TEXT: &str = "Saved in";

struct TreeView<'a> {
    collection: &'a Collection,
    folder: Option<&'a Path>,
    active: Option<&'a ItemBinding>,
    active_path: &'a [Id],
    awaiting_save: &'a [&'a ItemBinding],
    filter: &'a str,
    order: SidebarOrder,
    scroll_to_active: bool,
    actions: &'a mut Vec<Action>,
}

pub(super) fn show(ui: &mut Ui, state: &AppState, filter: &str, actions: &mut Vec<Action>) {
    let active = state.active().and_then(|tab| tab.scope());
    let active_path = follow::active_path(state);
    let scroll_to_active = follow::active_request(ui.ctx(), state, &active_path);
    let awaiting_save: Vec<&ItemBinding> = state
        .tabs_awaiting_save()
        .filter_map(|tab| tab.binding.as_ref())
        .collect();
    let order = state.interface().sidebar_order;
    let mut shown_any = false;
    for (index, collection) in order.arrange_collections(&state.workspace.collections) {
        if collection.matches_filter(filter) {
            shown_any = true;
            let mut view = TreeView {
                collection,
                folder: state.linked_folder(collection.id()),
                active,
                active_path: &active_path,
                awaiting_save: &awaiting_save,
                filter,
                order,
                scroll_to_active,
                actions: &mut *actions,
            };
            collection_node(ui, &mut view, index);
        }
    }
    if !shown_any {
        ui.weak(NO_MATCH_TEXT);
    }
}

fn collection_node(ui: &mut Ui, view: &mut TreeView, index: usize) {
    let collection = view.collection;
    let folder = view.folder;
    let id = nodes::collection(collection);
    let row = BranchRow::collection(&collection.info.name)
        .count(collection.request_count())
        .holds_active(view.active_path.contains(&id));
    let mut added = None;
    let mut response = branch::show_with_button(
        ui,
        id,
        !view.filter.is_empty(),
        row,
        |ui, hovered| {
            let (button, chosen) = add_menu::show(ui, collection.id(), None, hovered);
            added = chosen;
            Some(button)
        },
        |ui| items(ui, view, &collection.item),
    );
    reveal::scroll_if_revealed(&response, id);
    if let Some(folder) = folder {
        response = response.on_hover_text(format!("{SAVED_IN_TEXT} {}", folder.display()));
    }
    view.actions.extend(added);
    menus::collection(&response, collection, folder, view.actions);
    if view.order.allows_dragging() {
        drag::begin_collection(&response, collection.id());
        drag::accept_collection(ui, &response, index, view.actions);
        drag::accept(
            ui,
            &response,
            collection,
            DropSlot::CollectionRoot,
            view.actions,
        );
    }
}

fn drag_item(ui: &Ui, view: &mut TreeView, response: &Response, item_id: &str, slot: DropSlot) {
    if view.order.allows_dragging() {
        drag::begin(response, view.collection.id(), item_id);
        drag::accept(ui, response, view.collection, slot, view.actions);
    }
}

fn items(ui: &mut Ui, view: &mut TreeView, items: &[Item]) {
    for item in view.order.arrange_items(items) {
        if view.filter.is_empty() || item.matches_filter(view.filter) {
            item_node(ui, view, item);
        }
    }
}

fn item_node(ui: &mut Ui, view: &mut TreeView, item: &Item) {
    if item.id.is_none() {
        return;
    }
    if item.is_folder() {
        folder_node(ui, view, item);
    } else {
        request_node(ui, view, item);
    }
}

fn folder_node(ui: &mut Ui, view: &mut TreeView, item: &Item) {
    let Some(item_id) = item.id.as_deref() else {
        return;
    };
    let collection = view.collection;
    let id = nodes::folder(collection, item_id);
    let row = BranchRow::folder(item.display_name())
        .count(item.request_count())
        .holds_active(view.active_path.contains(&id));
    let mut added = None;
    let response = branch::show_with_button(
        ui,
        id,
        !view.filter.is_empty(),
        row,
        |ui, hovered| {
            let (button, chosen) = add_menu::show(ui, collection.id(), Some(item_id), hovered);
            added = chosen;
            Some(button)
        },
        |ui| items(ui, view, item.children()),
    );
    view.actions.extend(added);
    drag_item(ui, view, &response, item_id, DropSlot::IntoFolder(item_id));
    menus::item(&response, collection.id(), item, view.actions);
}

fn request_node(ui: &mut Ui, view: &mut TreeView, item: &Item) {
    let Some(item_id) = item.id.as_deref() else {
        return;
    };
    let collection = view.collection;
    let selected = view
        .active
        .is_some_and(|binding| binding.points_at(collection.id(), item_id));
    let unsaved = view
        .awaiting_save
        .iter()
        .any(|binding| binding.points_at(collection.id(), item_id));
    let mark = if unsaved { UNSAVED_MARK } else { "" };
    let name = format!("{}{mark}", item.display_name());
    let title = aligned_request_title(ui, item.method_name(), &name);
    let response = ui.add(list_row(ui, selected, row_label(title)).sense(Sense::click_and_drag()));
    if selected && view.scroll_to_active && !is_fully_shown(ui, &response) {
        response.scroll_to_me(Some(Align::Center));
    }
    if response.clicked() {
        follow::chosen_in_tree(ui.ctx());
        view.actions.push(Action::OpenItem {
            collection_id: collection.id().to_string(),
            item_id: item_id.to_string(),
        });
    }
    drag_item(ui, view, &response, item_id, DropSlot::Beside(item_id));
    menus::item(&response, collection.id(), item, view.actions);
    if selected {
        examples::rows(ui, collection.id(), item_id, item, view.actions);
    }
}

fn is_fully_shown(ui: &Ui, row: &Response) -> bool {
    ui.clip_rect().y_range().contains(row.rect.top())
        && ui.clip_rect().y_range().contains(row.rect.bottom())
}
