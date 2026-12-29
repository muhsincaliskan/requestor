use super::{open, response, state_with_request};
use crate::failure::SendFailure;
use crate::response::ChangesUnavailable;
use crate::state::{Action, AppState, Effect, Exchange, TabId};

fn send_and_receive(state: &mut AppState, tab: TabId, body: &[u8]) {
    let effects = state.apply(Action::Send(tab), 0.0);
    let [Effect::Send { job, .. }] = effects.as_slice() else {
        panic!("expected one send effect");
    };
    let job = *job;
    state.apply(
        Action::SendFinished {
            tab,
            job,
            result: Ok(response(body)),
        },
        0.0,
    );
}

fn added_and_removed(state: &mut AppState, tab: TabId) -> Option<(usize, usize)> {
    let Exchange::Completed(view) = &mut state.tab_mut(tab).unwrap().exchange else {
        return None;
    };
    let diff = view.changes().ok()?;
    Some((diff.added, diff.removed))
}

#[test]
fn a_second_response_is_compared_with_the_first_one_in_the_same_tab() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    send_and_receive(&mut state, tab, b"one\ntwo");
    let Exchange::Completed(first) = &state.tab(tab).unwrap().exchange else {
        panic!("expected a response");
    };
    assert!(!first.has_previous());

    send_and_receive(&mut state, tab, b"one\n2");
    assert_eq!(added_and_removed(&mut state, tab), Some((1, 1)));
}

#[test]
fn a_failed_send_leaves_nothing_to_compare_with() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    send_and_receive(&mut state, tab, b"one");
    let effects = state.apply(Action::Send(tab), 0.0);
    let [Effect::Send { job, .. }] = effects.as_slice() else {
        panic!("expected one send effect");
    };
    let job = *job;
    state.apply(
        Action::SendFinished {
            tab,
            job,
            result: Err(SendFailure::new("refused", "")),
        },
        0.0,
    );
    send_and_receive(&mut state, tab, b"two");
    assert_eq!(added_and_removed(&mut state, tab), None);
}

#[test]
fn sending_again_before_the_answer_keeps_the_response_to_compare_with() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    send_and_receive(&mut state, tab, b"one");
    let first = state.apply(Action::Send(tab), 0.0);
    let [Effect::Send { job: dropped, .. }] = first.as_slice() else {
        panic!("expected one send effect");
    };
    let dropped = *dropped;
    let second = state.apply(Action::Send(tab), 0.0);
    assert!(second
        .iter()
        .any(|effect| matches!(effect, Effect::AbortSend(job) if *job == dropped)));
    let job = second
        .iter()
        .find_map(|effect| match effect {
            Effect::Send { job, .. } => Some(*job),
            _ => None,
        })
        .unwrap();
    state.apply(
        Action::SendFinished {
            tab,
            job,
            result: Ok(response(b"two")),
        },
        0.0,
    );
    assert_eq!(added_and_removed(&mut state, tab), Some((1, 1)));
}

#[test]
fn the_shown_response_stays_while_waiting_and_returns_after_a_cancel() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    send_and_receive(&mut state, tab, b"one");
    let shown = |state: &mut AppState| {
        let exchange = &mut state.tab_mut(tab).unwrap().exchange;
        exchange
            .shown_response_mut()
            .map(|view| view.body_bytes().to_vec())
    };
    state.apply(Action::Send(tab), 0.0);
    assert!(state.tab(tab).unwrap().is_sending());
    assert_eq!(shown(&mut state).as_deref(), Some(b"one".as_slice()));
    state.apply(Action::CancelSend(tab), 0.0);
    assert!(!state.tab(tab).unwrap().is_sending());
    assert_eq!(shown(&mut state).as_deref(), Some(b"one".as_slice()));
}

#[test]
fn binary_responses_explain_why_they_are_not_compared() {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    send_and_receive(&mut state, tab, b"text");
    send_and_receive(&mut state, tab, &[0x00, 0xff, 0x00]);
    let Exchange::Completed(view) = &mut state.tab_mut(tab).unwrap().exchange else {
        panic!("expected a response");
    };
    assert!(view.has_previous());
    assert_eq!(view.changes().err(), Some(ChangesUnavailable::Binary));
}
