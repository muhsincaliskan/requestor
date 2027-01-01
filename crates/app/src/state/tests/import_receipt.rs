use requestor_core::collection::Collection;
use requestor_core::import::import_text;
use requestor_core::migration::MigrationReport;
use requestor_core::workspace::Workspace;

use super::state_with;
use crate::state::{Action, AppState, Effect, ImportReceipt, Overlay, ReceiptTone};

const SHOWN_UNTIL: f64 = 12.0;

fn import(state: &mut AppState, name: &str) {
    let text = Collection::new(name).to_json_pretty().unwrap();
    state.apply(Action::ImportText(text), 0.0);
}

fn receipt(state: &AppState) -> &ImportReceipt {
    &state.import_toast.as_ref().unwrap().receipt
}

fn finish(state: &mut AppState, report: MigrationReport) {
    let effects = state.apply(Action::ImportFiles(Vec::new()), 0.0);
    let [Effect::ImportFiles { job, .. }] = effects.as_slice() else {
        panic!("expected an import job, got {effects:?}");
    };
    let (job, report) = (*job, Box::new(report));
    state.apply(Action::MigrationFinished { job, report }, 0.0);
}

#[test]
fn an_import_says_what_arrived_and_where() {
    let mut state = state_with(Workspace::default());
    import(&mut state, "Orders");
    assert_eq!(receipt(&state).tone(), ReceiptTone::Success);
    assert_eq!(receipt(&state).title(), "Imported Orders");
    assert_eq!(
        receipt(&state).details(),
        ["Added to your collections with 0 requests."]
    );

    let curl = "curl https://example.test/a".to_string();
    state.apply(Action::ImportText(curl), 0.0);
    assert_eq!(receipt(&state).title(), "Opened GET example.test/a");
    assert!(!receipt(&state).can_undo());
}

#[test]
fn importing_the_same_collection_again_is_pointed_out_and_undone() {
    let mut state = state_with(Workspace::default());
    import(&mut state, "Orders");
    let first = state.workspace.collections[0].id().to_string();
    import(&mut state, "Orders");
    assert_eq!(receipt(&state).tone(), ReceiptTone::Repeated);
    assert_eq!(receipt(&state).title(), "Orders was already here");
    assert!(receipt(&state).details()[0].contains("2 collections"));

    state.overlay = Some(Overlay::Settings);
    state.apply(Action::UndoImport, 1.0);
    assert_eq!(state.workspace.collections.len(), 1);
    assert_eq!(state.workspace.collections[0].id(), first);
    assert_eq!(state.overlay, Some(Overlay::Settings));
    assert!(state.import_toast.is_none());
}

#[test]
fn a_mixed_import_counts_everything_and_names_what_failed() {
    let mut state = state_with(Workspace::default());
    import(&mut state, "Orders");
    let mut report = MigrationReport::default();
    report.add_collection(Collection::new("Orders"));
    report.add_collection(Collection::new("Auth"));
    report.record("e.json", import_text(r#"{"name":"Staging","values":[]}"#));
    report.record("a.curl", import_text("curl https://example.test/a"));
    report.fail("broken.json", "invalid JSON");
    finish(&mut state, report);

    assert_eq!(receipt(&state).tone(), ReceiptTone::Problem);
    assert_eq!(
        receipt(&state).title(),
        "Imported 2 collections and 1 environment"
    );
    assert_eq!(
        receipt(&state).details(),
        [
            "Already here, so added again: Orders.",
            "Also opened 1 request in tabs.",
            "Not imported: broken.json (invalid JSON)",
        ]
    );
    state.apply(Action::UndoImport, 0.0);
    assert_eq!(state.workspace.collections.len(), 1);
    assert!(state.workspace.environments.is_empty());
}

#[test]
fn a_failed_import_gives_the_reason_once() {
    let mut state = state_with(Workspace::default());
    finish(
        &mut state,
        MigrationReport::failed("a.json", "invalid JSON"),
    );
    assert_eq!(receipt(&state).title(), "Could not import a.json");
    assert_eq!(receipt(&state).details(), ["invalid JSON"]);
}

#[test]
fn the_notification_goes_away_unless_it_is_kept_open() {
    let mut state = state_with(Workspace::default());
    import(&mut state, "Orders");
    let toast = state.import_toast.as_mut().unwrap();
    assert!(toast.expires_in(SHOWN_UNTIL - 1.0).is_some());
    assert!(toast.expires_in(SHOWN_UNTIL).is_none());
    toast.keep_open(SHOWN_UNTIL - 1.0);
    assert!(toast.expires_in(SHOWN_UNTIL).is_some());
}

#[test]
fn opening_a_dialog_clears_the_notification_from_its_buttons() {
    let mut state = state_with(Workspace::default());
    import(&mut state, "Orders");
    state.apply(Action::Show(Overlay::Import(Default::default())), 1.0);
    assert!(state.import_toast.is_none());
}

#[test]
fn undo_keeps_a_collection_that_was_changed_after_the_import() {
    let mut state = state_with(Workspace::default());
    import(&mut state, "Orders");
    let collection_id = state.workspace.collections[0].id().to_string();
    state.apply(
        Action::AddFolder {
            collection_id,
            parent_id: None,
        },
        1.0,
    );
    state.apply(Action::UndoImport, 2.0);
    assert_eq!(state.workspace.collections.len(), 1);
    assert!(state.notice(2.0).unwrap().text.contains("was kept"));
}

#[test]
fn twins_in_one_import_are_not_called_already_here() {
    let mut state = state_with(Workspace::default());
    let mut report = MigrationReport::default();
    report.add_collection(Collection::new("Orders"));
    report.add_collection(Collection::new("Orders"));
    finish(&mut state, report);
    assert_eq!(receipt(&state).tone(), ReceiptTone::Success);
}
