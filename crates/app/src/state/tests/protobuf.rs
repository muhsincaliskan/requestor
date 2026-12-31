use std::path::PathBuf;

use requestor_core::header::Header;

use super::{open, response, state_with_request};
use crate::response::{ProtobufStage, ResponseView};
use crate::state::{Action, AppState, Effect, Exchange, TabId};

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
