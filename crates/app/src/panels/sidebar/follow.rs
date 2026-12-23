use eframe::egui::{Context, Id};
use requestor_core::collection::Collection;

use super::nodes;
use crate::state::{AppState, ItemBinding};

const FOLLOW_ID: &str = "sidebar-follow";

#[derive(Clone, Default)]
struct Follow {
    target: Option<ItemBinding>,
    opened: Vec<Id>,
    scroll_pending: bool,
    chosen_in_tree: bool,
}

impl Follow {
    fn track(&mut self, ctx: &Context, target: Option<&ItemBinding>, path: &[Id]) -> bool {
        let chosen_in_tree = std::mem::take(&mut self.chosen_in_tree);
        if self.target.as_ref() != target {
            self.target = target.cloned();
            self.scroll_pending = target.is_some();
            self.open(ctx, path, chosen_in_tree);
        }
        std::mem::take(&mut self.scroll_pending)
    }

    fn open(&mut self, ctx: &Context, path: &[Id], chosen_in_tree: bool) {
        let closed: Vec<Id> = path
            .iter()
            .copied()
            .filter(|id| !nodes::is_open(ctx, *id))
            .collect();
        if path.is_empty() || (chosen_in_tree && closed.is_empty()) {
            return;
        }
        let (kept, left): (Vec<Id>, Vec<Id>) =
            self.opened.drain(..).partition(|id| path.contains(id));
        for id in left {
            nodes::set_open_at_once(ctx, id, false);
        }
        for id in &closed {
            nodes::set_open_at_once(ctx, *id, true);
        }
        self.opened = kept;
        self.opened.extend(closed);
    }
}

fn update<R>(ctx: &Context, change: impl FnOnce(&mut Follow) -> R) -> R {
    let key = Id::new(FOLLOW_ID);
    let mut follow: Follow = ctx.data(|data| data.get_temp(key)).unwrap_or_default();
    let result = change(&mut follow);
    ctx.data_mut(|data| data.insert_temp(key, follow));
    result
}

pub(super) fn active_path(state: &AppState) -> Vec<Id> {
    state
        .active()
        .and_then(|tab| tab.scope())
        .and_then(|target| {
            let collection = state.workspace.collection(&target.collection_id)?;
            nodes::path_to(collection, &target.item_id)
        })
        .unwrap_or_default()
}

pub(super) fn active_request(ctx: &Context, state: &AppState, path: &[Id]) -> bool {
    let target = state.active().and_then(|tab| tab.scope());
    update(ctx, |follow| follow.track(ctx, target, path))
}

pub(super) fn chosen_in_tree(ctx: &Context) {
    update(ctx, |follow| follow.chosen_in_tree = true);
}

pub(super) fn locate_again(ctx: &Context) {
    update(ctx, |follow| follow.target = None);
}

pub(super) fn scroll_again(ctx: &Context) {
    update(ctx, |follow| follow.scroll_pending = true);
}

pub(super) fn keep_as_user_left_it(ctx: &Context, node: Id) {
    update(ctx, |follow| follow.opened.retain(|id| *id != node));
}

pub(super) fn collapse_all(ctx: &Context, collections: &[Collection]) {
    for id in nodes::all(collections) {
        nodes::set_open_at_once(ctx, id, false);
    }
    update(ctx, |follow| follow.opened.clear());
}
