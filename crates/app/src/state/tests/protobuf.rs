use std::path::PathBuf;

use requestor_core::draft::{BodyKind, FileSlot};
use requestor_core::header::Header;

use super::{open, response, state_with_request};
use crate::response::{ProtobufStage, ResponseView};
use crate::state::{Action, AppState, Effect, Exchange, RequestFile, TabId};

const SCHEMA: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/protobuf/single.proto"
);
const BODY: &[u8] = b"\x0a\x05\xc3\xa7ay!";

fn state_with_protobuf() -> (AppState, TabId) {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    let mut received = response(BODY);
    received.headers = vec![Header::new("Content-Type", "application/x-protobuf")];
    state.tab_mut(tab).unwrap().exchange =
        Exchange::Completed(Box::new(ResponseView::from_response(received, true)));
    (state, tab)
}

#[test]
fn the_picked_schema_decodes_the_response_of_its_tab() {
    let (mut state, tab) = state_with_protobuf();
    let effects = state.apply(Action::ChooseProtoFile(tab), 0.0);
    assert!(matches!(effects.as_slice(), [Effect::PickProtoFile(picked)] if *picked == tab));

    let path = PathBuf::from(SCHEMA);
    state.apply(Action::ProtoFilePicked { tab, path }, 0.0);
    let exchange = &mut state.tab_mut(tab).unwrap().exchange;
    let view = exchange.shown_response_mut().unwrap();
    assert_eq!(
        view.protobuf_stage(),
        ProtobufStage::Decoded { unknown_fields: 0 }
    );
    assert_eq!(view.display().text(), "{\n  \"text\": \"çay!\"\n}");
}

#[test]
fn the_received_bytes_are_offered_for_saving() {
    let (mut state, tab) = state_with_protobuf();
    let effects = state.apply(Action::ChooseReceivedBodyLocation(tab), 0.0);
    let [Effect::PickResponseLocation(file)] = effects.as_slice() else {
        panic!("expected a location choice, got {effects:?}");
    };
    assert_eq!(file.name, "list.pb");
    assert_eq!(file.contents, BODY);
}

fn pick_request_schema(state: &mut AppState, tab: TabId) {
    let file = RequestFile {
        tab,
        slot: FileSlot::ProtoSchema,
    };
    let path = PathBuf::from(SCHEMA);
    state.apply(Action::RequestFilePicked { file, path }, 0.0);
}

fn state_with_protobuf_body() -> (AppState, TabId) {
    let (mut state, collection_id, item_id) = state_with_request();
    let tab = open(&mut state, &collection_id, &item_id);
    let body = &mut state.tab_mut(tab).unwrap().draft.body;
    body.switch_to(BodyKind::Protobuf);
    body.raw.clear();
    pick_request_schema(&mut state, tab);
    (state, tab)
}

#[test]
fn picking_a_schema_with_one_message_readies_the_request_body() {
    let (state, tab) = state_with_protobuf_body();
    let open = state.tab(tab).unwrap();
    assert!(open.unsaved);
    assert_eq!(open.draft.body.protobuf.schema_path, SCHEMA);
    assert!(!open.draft.body.protobuf.message.is_empty());
    assert_eq!(open.draft.body.raw, "{\n  \"text\": \"\"\n}");
}

#[test]
fn a_field_the_schema_does_not_know_is_reported_while_writing() {
    let (mut state, tab) = state_with_protobuf_body();
    let open = state.tab_mut(tab).unwrap();
    assert_eq!(open.proto_schema.mismatch(&open.draft.body), None);
    open.draft.body.raw = "{\"txet\": \"\"}".to_string();
    let mismatch = open.proto_schema.mismatch(&open.draft.body).unwrap();
    assert!(mismatch.starts_with("txet: "));
    open.draft.body.raw = "{\"txet\": \"{{a}}\"}".to_string();
    assert_eq!(open.proto_schema.mismatch(&open.draft.body), None);
}

#[test]
fn the_encoded_body_is_offered_for_saving() {
    let (mut state, tab) = state_with_protobuf_body();
    state.tab_mut(tab).unwrap().draft.body.raw = "{\"text\": \"çay!\"}".to_string();
    let effects = state.apply(Action::ChooseEncodedBodyLocation(tab), 0.0);
    let [Effect::PickResponseLocation(file)] = effects.as_slice() else {
        panic!("expected a location choice, got {effects:?}");
    };
    assert!(file.name.ends_with(".pb"));
    assert_eq!(file.contents, BODY);
}
