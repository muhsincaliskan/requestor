use requestor_core::draft::FileSlot;
use requestor_core::workspace::PaneArrangement;

use super::{open, state_with_request, LATER};
use crate::state::{Action, Effect, RequestFile};

#[test]
fn a_changed_layout_is_saved_with_the_session() {
    let (mut state, _, _) = state_with_request();
    state
        .workspace
        .session
        .layout
        .remember_request_share(PaneArrangement::Stacked, 0.3);
    state.apply(Action::LayoutChanged, 0.0);
    let writes = state.tick(LATER);
    assert!(writes
        .iter()
        .any(|write| matches!(write, Effect::Persist(_))));
    let layout = &state.workspace.session.layout;
    assert_eq!(layout.request_share(PaneArrangement::Stacked), 0.3);
}

#[test]
fn only_new_requests_ask_for_the_url_focus() {
    let (mut state, collection_id, item_id) = state_with_request();
    let saved = open(&mut state, &collection_id, &item_id);
    assert!(!state.tab(saved).unwrap().focuses_url);
    state.apply(Action::NewTab, 0.0);
    assert!(state.active().unwrap().focuses_url);
    let parent_id = None;
    state.apply(
        Action::AddRequest {
            collection_id,
            parent_id,
        },
        0.0,
    );
    assert!(state.active().unwrap().focuses_url);
}

#[test]
fn a_picked_file_lands_in_the_request_and_marks_it_edited() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    let file = RequestFile {
        tab,
        slot: FileSlot::WholeBody,
    };
    let effects = state.apply(Action::ChooseRequestFile(file), 0.0);
    assert!(matches!(effects[..], [Effect::PickRequestFile(asked)] if asked == file));
    state.apply(
        Action::RequestFilePicked {
            file,
            path: "/tmp/a.bin".into(),
        },
        0.0,
    );
    let open = state.tab(tab).unwrap();
    assert_eq!(open.draft.body.file_path, "/tmp/a.bin");
    assert!(open.unsaved);
}
