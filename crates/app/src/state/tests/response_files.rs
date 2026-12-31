use super::{open, response, state_with_request};
use crate::response::{ResponseFile, ResponseView};
use crate::state::notice::NoticeLevel;
use crate::state::{Action, AppState, Effect, ExampleRef, Exchange, TabId};

const BODY: &[u8] = b"{\"ok\":true}";
const LAID_OUT: &[u8] = b"{\n  \"ok\": true\n}";

fn complete(state: &mut AppState, tab: TabId, truncated: bool) {
    let mut received = response(BODY);
    received.truncated = truncated;
    state.tab_mut(tab).unwrap().exchange =
        Exchange::Completed(Box::new(ResponseView::from_response(received, true)));
}

fn picked(state: &mut AppState, action: Action) -> ResponseFile {
    let mut effects = state.apply(action, 0.0);
    match effects.pop() {
        Some(Effect::PickResponseLocation(file)) => file,
        other => panic!("expected a location choice, got {other:?}"),
    }
}

#[test]
fn a_response_is_written_to_the_chosen_file() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    complete(&mut state, tab, false);
    let file = picked(&mut state, Action::ChooseResponseLocation(tab));
    assert_eq!(file.name, "list.json");

    let folder = std::env::temp_dir().join(format!("requestor-response-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(&file.name);
    let effects = state.apply(
        Action::WriteResponse {
            path: path.clone(),
            file,
        },
        0.0,
    );
    for effect in effects {
        effect.store().unwrap();
    }
    let written = std::fs::read(&path).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(written, LAID_OUT);
    assert_eq!(state.notice(0.0).unwrap().level, NoticeLevel::Info);
}

#[test]
fn saving_a_cut_off_response_warns_about_the_missing_part() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    complete(&mut state, tab, true);
    let file = picked(&mut state, Action::ChooseResponseLocation(tab));
    let path = file.name.clone().into();
    state.apply(Action::WriteResponse { path, file }, 0.0);
    assert_eq!(state.notice(0.0).unwrap().level, NoticeLevel::Warning);
}

#[test]
fn a_saved_example_offers_its_response_from_the_sidebar_and_from_its_tab() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    complete(&mut state, tab, false);
    state.apply(Action::SaveExample(tab), 0.0);
    let example = ExampleRef {
        collection_id,
        item_id,
        index: 0,
    };

    let from_sidebar = picked(
        &mut state,
        Action::ChooseExampleResponseLocation(example.clone()),
    );
    state.apply(Action::OpenExample(example), 0.0);
    let opened = state.active_tab.unwrap();
    let from_tab = picked(&mut state, Action::ChooseResponseLocation(opened));
    for file in [from_sidebar, from_tab] {
        assert_eq!(file.name, "list › 200 OK.json");
        assert_eq!(file.contents, LAID_OUT);
    }
}

#[test]
fn a_tab_without_a_response_has_nothing_to_save() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    assert!(state
        .apply(Action::ChooseResponseLocation(tab), 0.0)
        .is_empty());
}
