use requestor_core::collection::Event;
use requestor_core::history::HistoryEntry;

use super::{open, state_with_request};
use crate::state::{Action, AppState, Effect, Exchange, Overlay, TabId};

const SKIP: &str = "pm.execution.skipRequest();";
const UNCONVERTIBLE: &str = "check(() => pm.execution.skipRequest());";

fn before(line: &str) -> Option<Vec<Event>> {
    let events = serde_json::json!([{"listen": "prerequest", "script": {"exec": [line]}}]);
    serde_json::from_value(events).unwrap()
}

fn headline(state: &AppState, tab: TabId) -> &str {
    match &state.tab(tab).unwrap().exchange {
        Exchange::Failed(failure) => &failure.headline,
        _ => "",
    }
}

#[test]
fn a_collection_script_can_skip_the_request() {
    let (mut state, collection_id, item_id) = state_with_request();
    state
        .workspace
        .collection_mut(&collection_id)
        .unwrap()
        .event = before(SKIP);
    let tab = open(&mut state, &collection_id, &item_id);
    assert!(state.apply(Action::Send(tab), 1.0).is_empty());
    assert_eq!(headline(&state, tab), "The request was skipped");
    assert_eq!(state.overlay, None);
}

#[test]
fn an_unconverted_guard_asks_before_sending() {
    let (mut state, collection_id, item_id) = state_with_request();
    state
        .workspace
        .collection_mut(&collection_id)
        .unwrap()
        .event = before(UNCONVERTIBLE);
    let tab = open(&mut state, &collection_id, &item_id);
    assert!(state.apply(Action::Send(tab), 1.0).is_empty());
    assert_eq!(state.overlay, Some(Overlay::ConfirmUnconvertedScript(tab)));
    let effects = state.apply(Action::SendDespiteScript(tab), 2.0);
    assert!(matches!(effects.as_slice(), [Effect::Send { .. }]));
}

#[test]
fn a_request_reopened_from_history_keeps_its_guard() {
    let (mut state, collection_id, item_id) = state_with_request();
    let item = state
        .workspace
        .collection_mut(&collection_id)
        .unwrap()
        .find_item_mut(&item_id)
        .unwrap();
    item.event = before(SKIP);
    let entry =
        HistoryEntry::new("list", item.full_request().unwrap()).sent_from(&collection_id, &item_id);
    state.apply(Action::OpenHistoryEntry(Box::new(entry)), 0.0);
    let tab = state.active_tab.unwrap();
    assert!(state.apply(Action::Send(tab), 1.0).is_empty());
    assert_eq!(headline(&state, tab), "The request was skipped");
}
