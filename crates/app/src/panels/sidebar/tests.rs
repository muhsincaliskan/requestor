use eframe::egui::{vec2, Context, Id, RawInput, Rect};
use requestor_core::collection::{Collection, Item, Request, Url};
use requestor_core::workspace::{LoadedWorkspace, Workspace, WorkspaceStore};

use super::filter_row::FILTER_ID;
use crate::state::AppState;

mod navigation;

const STORE_ROOT: &str = "requestor-sidebar-tests";
const LONG_NAME: &str = "A collection or folder name far wider than a narrow sidebar can show";
const MATCHING_FILTER: &str = "ping";
const NARROW_WIDTH: f32 = 180.0;
const SCREEN: (f32, f32) = (1280.0, 800.0);
const FRAMES: usize = 3;
const SETTLING_FRAMES: usize = 60;

fn state() -> AppState {
    let mut collection = Collection::new(LONG_NAME);
    let folder = collection
        .add_item(None, Item::folder(LONG_NAME.to_string(), Vec::new()))
        .unwrap();
    let request = Request::new("GET", Url::Raw("https://x.test".to_string()));
    collection
        .add_item(
            Some(&folder),
            Item::for_request("Ping".to_string(), request),
        )
        .unwrap();
    let mut workspace = Workspace::default();
    workspace.add_collection(collection);
    let loaded = LoadedWorkspace {
        workspace,
        ..LoadedWorkspace::default()
    };
    AppState::new(loaded, WorkspaceStore::new(STORE_ROOT))
}

fn context() -> Context {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    ctx
}

fn input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(
            Default::default(),
            vec2(SCREEN.0, SCREEN.1),
        )),
        ..RawInput::default()
    }
}

fn used_width(state: &mut AppState, width: f32) -> f32 {
    let ctx = context();
    ctx.data_mut(|data| data.insert_temp(Id::new(FILTER_ID), MATCHING_FILTER.to_string()));
    let mut used = 0.0;
    for _ in 0..FRAMES {
        let mut output = ctx.run_ui(input(), |ui| {
            let mut actions = Vec::new();
            let shown = ui.allocate_ui(vec2(width, SCREEN.1), |ui| {
                super::show(ui, state, &mut actions);
            });
            used = shown.response.rect.width();
        });
        output.textures_delta.clear();
    }
    used
}

#[test]
fn long_collection_and_folder_names_never_widen_a_narrow_sidebar() {
    let mut state = state();
    assert!(used_width(&mut state, NARROW_WIDTH) <= NARROW_WIDTH);
}
