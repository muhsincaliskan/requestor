use std::path::PathBuf;

use requestor_core::collection::{Collection, Item, Request, Url};
use requestor_core::migration::MigrationReport;
use requestor_core::workspace::Workspace;

use super::state_with;
use crate::state::{Action, AppState, Effect, ImportForm, Overlay, ReviewKind};

const REQUESTS: usize = 9;

fn orders() -> Collection {
    let requests = (0..REQUESTS)
        .map(|index| {
            let request = Request::new("POST", Url::Raw("https://example.test".to_string()));
            Item::for_request(format!("Order {index}"), request)
        })
        .collect();
    let mut collection = Collection::new("Orders");
    collection
        .item
        .push(Item::folder("All".to_string(), requests));
    collection
}

fn state_with_dialog(workspace: Workspace) -> AppState {
    let mut state = state_with(workspace);
    state.apply(Action::Show(Overlay::Import(ImportForm::default())), 0.0);
    state
}

fn form(state: &AppState) -> &ImportForm {
    match &state.overlay {
        Some(Overlay::Import(form)) => form,
        other => panic!("expected the import dialog, got {other:?}"),
    }
}

fn drop_several(state: &mut AppState) -> u64 {
    let paths = vec![PathBuf::from("a.json"), PathBuf::from("b.json")];
    match state.apply(Action::FilesDropped(paths), 0.0).as_slice() {
        [Effect::ImportFiles { job, .. }] => *job,
        other => panic!("expected an import job, got {other:?}"),
    }
}

fn finish(state: &mut AppState, job: u64, report: MigrationReport) {
    let report = Box::new(report);
    state.apply(Action::MigrationFinished { job, report }, 0.0);
}

#[test]
fn pasted_text_is_shown_before_it_is_imported() {
    let mut workspace = Workspace::default();
    workspace.add_collection(Collection::new("Orders"));
    let mut state = state_with_dialog(workspace);
    let text = orders().to_json_pretty().unwrap();
    state.apply(Action::ImportText(text), 0.0);

    assert_eq!(state.workspace.collections.len(), 1);
    let review = form(&state).review.as_ref().unwrap();
    assert_eq!(review.repeated_names(), ["Orders"]);
    let entry = &review.entries[0];
    assert_eq!(entry.kind, ReviewKind::Collection);
    assert_eq!(entry.contents, "Collection, 9 requests in 1 folder");
    let shown = entry.outline.len() - 1;
    assert_eq!(entry.hidden_requests, REQUESTS - shown);
    assert_eq!(entry.outline[1].depth, 1);

    state.apply(Action::ConfirmImport, 0.0);
    assert!(state.overlay.is_none());
    assert_eq!(state.workspace.collections.len(), 2);
    assert!(state.import_toast.is_some());
}

#[test]
fn several_files_are_read_in_the_background_and_then_shown() {
    let mut state = state_with_dialog(Workspace::default());
    let job = drop_several(&mut state);
    assert!(form(&state).is_reading());

    let mut report = MigrationReport::default();
    report.add_collection(orders());
    report.fail("b.json", "invalid JSON");
    finish(&mut state, job, report);
    assert!(state.workspace.collections.is_empty());
    assert!(!state.migration.is_working());
    let review = form(&state).review.as_ref().unwrap();
    assert_eq!(review.report.failures.len(), 1);
}

#[test]
fn closing_the_dialog_while_files_are_read_imports_nothing() {
    let mut state = state_with_dialog(Workspace::default());
    let job = drop_several(&mut state);
    state.overlay = None;
    let mut report = MigrationReport::default();
    report.add_collection(orders());
    finish(&mut state, job, report);
    assert!(state.workspace.collections.is_empty());
    assert!(!state.migration.is_working());
}

#[test]
fn files_without_anything_to_import_give_the_reason() {
    let mut state = state_with_dialog(Workspace::default());
    let job = drop_several(&mut state);
    finish(
        &mut state,
        job,
        MigrationReport::failed("a.json", "invalid JSON"),
    );
    assert!(form(&state).review.is_none());
    assert_eq!(
        form(&state).error.as_deref(),
        Some("Could not import a.json: invalid JSON")
    );
}

#[test]
fn a_newer_batch_replaces_one_still_being_read() {
    let mut state = state_with_dialog(Workspace::default());
    let first = drop_several(&mut state);
    let second = drop_several(&mut state);
    let mut report = MigrationReport::default();
    report.add_collection(orders());
    finish(&mut state, first, report.clone());
    assert!(form(&state).review.is_none());
    finish(&mut state, second, report);
    assert!(form(&state).review.is_some());
}

#[test]
fn a_bad_paste_keeps_the_review_that_was_ready() {
    let mut state = state_with_dialog(Workspace::default());
    let text = orders().to_json_pretty().unwrap();
    state.apply(Action::ImportText(text), 0.0);
    state.apply(Action::ImportText("{\"neither\":true}".to_string()), 0.0);
    assert!(form(&state).error.is_some());
    assert!(form(&state).review.is_some());
}

#[test]
fn a_batch_that_fails_completely_lists_every_file() {
    let mut state = state_with_dialog(Workspace::default());
    let job = drop_several(&mut state);
    let mut report = MigrationReport::failed("a.json", "invalid JSON");
    report.fail("b.json", "nothing to import");
    finish(&mut state, job, report);
    let review = form(&state).review.as_ref().unwrap();
    assert!(review.is_empty());
    assert_eq!(review.report.failures.len(), 2);
}
