use eframe::egui::collapsing_header::CollapsingState;
use eframe::egui::{Context, Id};
use requestor_core::collection::{Collection, Item};

const COLLECTION_NODE_ID: &str = "sidebar-collection";
const FOLDER_NODE_ID: &str = "sidebar-folder";

pub(super) fn collection(collection: &Collection) -> Id {
    Id::new((COLLECTION_NODE_ID, collection.id()))
}

pub(super) fn folder(collection: &Collection, folder_id: &str) -> Id {
    Id::new((FOLDER_NODE_ID, collection.id(), folder_id))
}

pub(super) fn path_to(owner: &Collection, item_id: &str) -> Option<Vec<Id>> {
    let folders = owner.ancestors_of(item_id)?;
    let mut path = vec![collection(owner)];
    path.extend(
        folders
            .iter()
            .filter_map(|item| item.id.as_deref())
            .map(|id| folder(owner, id)),
    );
    Some(path)
}

pub(super) fn all(collections: &[Collection]) -> Vec<Id> {
    let mut nodes = Vec::new();
    for owner in collections {
        nodes.push(collection(owner));
        push_folders(owner, &owner.item, &mut nodes);
    }
    nodes
}

fn push_folders(owner: &Collection, items: &[Item], nodes: &mut Vec<Id>) {
    for item in items.iter().filter(|item| item.is_folder()) {
        nodes.extend(item.id.as_deref().map(|id| folder(owner, id)));
        push_folders(owner, item.children(), nodes);
    }
}

pub(super) fn is_open(ctx: &Context, id: Id) -> bool {
    CollapsingState::load(ctx, id).is_some_and(|state| state.is_open())
}

pub(super) fn set_open_at_once(ctx: &Context, id: Id, open: bool) {
    let mut state = CollapsingState::load_with_default_open(ctx, id, false);
    state.set_open(open);
    state.store(ctx);
    ctx.animate_bool_with_time(id, open, 0.0);
}
