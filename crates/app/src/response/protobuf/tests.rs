use std::path::PathBuf;
use std::time::Duration;

use requestor_core::header::Header;
use requestor_core::response::{HttpResponse, ResponseFormat};

use super::ProtobufStage;
use crate::response::{BodyLayout, ChangesUnavailable, ResponseView};

const CITY: &str = "geo.City";
const BODY: &[u8] = "\u{a}\u{9}İstanbul\u{10}\u{22}".as_bytes();
const JSON: &str = "{\n  \"name\": \"İstanbul\",\n  \"code\": 34\n}";

pub fn schema_file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/protobuf")
        .join(name)
}

fn received(content_type: &str, body: &[u8]) -> HttpResponse {
    HttpResponse {
        status: 200,
        reason: "OK".to_string(),
        version: "HTTP/1.1".to_string(),
        headers: vec![Header::new("Content-Type", content_type)],
        body: body.to_vec(),
        truncated: false,
        elapsed: Duration::ZERO,
        timing: None,
    }
}

fn protobuf(body: &[u8]) -> ResponseView {
    ResponseView::from_response(received("application/x-protobuf", body), true)
}

fn decoded() -> ResponseView {
    let mut view = protobuf(BODY);
    view.use_proto_file(&schema_file("city.proto"));
    view.choose_message(CITY);
    view
}

fn failure(view: &ResponseView) -> String {
    match view.protobuf_stage() {
        ProtobufStage::Failed(reason) => reason.to_string(),
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn a_decoded_body_is_shown_as_indented_json() {
    let mut view = protobuf(BODY);
    assert_eq!(view.protobuf_stage(), ProtobufStage::NeedsSchema);
    view.use_proto_file(&schema_file("city.proto"));
    assert_eq!(view.protobuf_stage(), ProtobufStage::NeedsMessage);
    view.choose_message(CITY);
    assert_eq!(
        view.protobuf_stage(),
        ProtobufStage::Decoded { unknown_fields: 0 }
    );
    assert_eq!(view.format, ResponseFormat::Json);
    assert_eq!(view.display().text(), JSON);
    view.set_filter("$.code".to_string());
    assert_eq!(view.filter_result_count(), Some(1));
}

#[test]
fn the_only_message_of_a_schema_is_chosen_right_away() {
    let mut view = protobuf(b"\x0a\x01x");
    view.use_proto_file(&schema_file("single.proto"));
    assert_eq!(view.display().text(), "{\n  \"text\": \"x\"\n}");
}

#[test]
fn a_faulty_schema_is_explained_and_leaves_the_body_undecoded() {
    let mut view = decoded();
    view.use_proto_file(&schema_file("faulty.proto"));
    assert_eq!(
        failure(&view),
        "Could not read the schema: faulty.proto, line 4: expected \"=\", found \"1\""
    );
    assert_eq!(view.format, ResponseFormat::Binary);
}

#[test]
fn a_body_of_another_message_is_explained() {
    let mut view = decoded();
    view.choose_message("geo.Country");
    assert_eq!(
        failure(&view),
        "Could not decode the body as geo.Country: population does not match the schema"
    );
    assert_eq!(view.format, ResponseFormat::Binary);
    view.choose_message(CITY);
    assert_eq!(view.display().text(), JSON);
}

#[test]
fn a_cut_off_body_blames_the_size_limit() {
    let mut response = received("application/x-protobuf", &BODY[..5]);
    response.truncated = true;
    let mut view = ResponseView::from_response(response, true);
    view.use_proto_file(&schema_file("city.proto"));
    view.choose_message(CITY);
    assert!(failure(&view).ends_with("The response was cut off at the size limit."));
}

#[test]
fn the_next_response_is_decoded_with_the_same_choice() {
    let mut first = decoded();
    let mut error_page =
        ResponseView::from_response(received("application/json", b"{\"a\":1}"), true)
            .with_presentation(Some(first.take_presentation()));
    assert_eq!(error_page.display().row_count(), 3);
    let mut second = protobuf(b"\x10\x06")
        .with_previous(first.into_comparison_base())
        .with_presentation(Some(error_page.take_presentation()));
    assert_eq!(second.display().text(), "{\n  \"code\": 6\n}");
    assert_eq!(second.changes().unwrap().removed, 2);
}

#[test]
fn an_undecoded_body_can_be_compared_once_it_is_decoded() {
    let mut second = protobuf(b"\x10\x06").with_previous(decoded().into_comparison_base());
    assert_eq!(second.changes().unwrap_err(), ChangesUnavailable::Binary);
    second.use_proto_file(&schema_file("city.proto"));
    second.choose_message(CITY);
    assert_eq!(second.changes().unwrap().removed, 2);
}

#[test]
fn both_the_json_and_the_received_bytes_can_be_saved() {
    let mut view = decoded();
    for layout in [BodyLayout::Pretty, BodyLayout::Raw] {
        view.set_layout(layout);
        let json = view.file_named_after("city");
        assert_eq!(json.name, "city.json");
        assert_eq!(json.contents, JSON.as_bytes());
    }
    let raw = view.received_file_named_after("city");
    assert_eq!(raw.name, "city.pb");
    assert_eq!(raw.contents, BODY);
    assert!(!view.is_storable_as_text());
}

#[test]
fn other_responses_are_not_treated_as_protobuf() {
    let mut view = ResponseView::from_response(received("application/json", b"{}"), true);
    assert!(!view.is_protobuf());
    view.use_proto_file(&schema_file("single.proto"));
    assert_eq!(view.display().text(), "{}");
}

#[test]
fn both_responses_are_compared_with_the_message_chosen_last() {
    let mut second =
        protobuf(b"\x10\x06").with_previous(protobuf(b"\x10\x05").into_comparison_base());
    second.use_proto_file(&schema_file("city.proto"));
    second.choose_message(CITY);
    assert_eq!(second.changes().unwrap().removed, 1);
    second.choose_message("geo.Point");
    assert!(second.has_previous());
    assert!(second.changes().unwrap().is_unchanged());
}

#[test]
fn the_schema_of_the_request_is_used_until_another_one_is_chosen() {
    let single = schema_file("single.proto");
    let view = protobuf(b"\x0a\x01x").with_request_proto_file(Some(&single));
    assert_eq!(view.protobuf_selection().file_name(), Some("single.proto"));
    assert_eq!(
        view.protobuf_stage(),
        ProtobufStage::Decoded { unknown_fields: 0 }
    );
    let city = schema_file("city.proto");
    let view = view.with_request_proto_file(Some(&city));
    assert_eq!(view.protobuf_selection().file_name(), Some("city.proto"));
    let view = decoded().with_request_proto_file(Some(&single));
    assert_eq!(view.protobuf_selection().file_name(), Some("city.proto"));
}
