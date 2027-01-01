use std::path::Path;

use crate::collection::{Body, ProtobufSource};
use crate::draft::{BodyDraft, BodyKind, FileSlot};
use crate::protobuf::ProtoSchema;

const CUSTOMER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/protobuf/customer.proto"
);
const ADDRESS: &str = "shop.v1.Customer.Address";
const ADDRESS_SAMPLE: &str = "{\n  \"city\": \"\",\n  \"line\": \"\"\n}";

fn schema() -> ProtoSchema {
    ProtoSchema::load(Path::new(CUSTOMER)).unwrap()
}

fn address_draft() -> BodyDraft {
    let mut draft = BodyDraft::default();
    draft.switch_to(BodyKind::Protobuf);
    draft.attach_file(FileSlot::ProtoSchema, CUSTOMER.to_string());
    draft.choose_proto_message(&schema(), ADDRESS);
    draft
}

#[test]
fn protobuf_bodies_are_saved_as_raw_json_and_reopen_as_protobuf() {
    let draft = address_draft();
    let body = draft.to_body().unwrap();
    let stored = serde_json::to_value(&body).unwrap();
    assert_eq!(stored["mode"], "raw");
    assert_eq!(stored["raw"], ADDRESS_SAMPLE);
    assert_eq!(stored["options"]["raw"]["language"], "json");
    assert_eq!(stored["protobuf"]["src"], CUSTOMER);
    assert_eq!(stored["protobuf"]["message"], ADDRESS);
    let reopened = BodyDraft::from_body(Some(&body));
    assert_eq!(reopened.kind, BodyKind::Protobuf);
    assert_eq!(reopened.protobuf, draft.protobuf);
    assert_eq!(reopened.to_body(), Some(body));
}

#[test]
fn the_schema_is_dropped_by_raw_and_kept_by_the_other_kinds() {
    let mut draft = address_draft();
    for (kind, is_kept) in [
        (BodyKind::None, true),
        (BodyKind::FormData, true),
        (BodyKind::Raw, false),
    ] {
        draft.kind = kind;
        let body = draft.to_body().unwrap();
        let reopened = BodyDraft::from_body(Some(&body));
        assert_eq!(reopened.kind, kind);
        let is_default = reopened.protobuf == ProtobufSource::default();
        assert_eq!(is_default, !is_kept, "{kind:?}");
    }
}

#[test]
fn a_foreign_protobuf_entry_is_left_alone() {
    for entry in ["7", r#"{"x":1}"#, r#"{"src":5,"message":""}"#] {
        let text = format!(
            r#"{{"mode":"raw","raw":"x","options":{{"raw":{{"language":"text"}}}},"protobuf":{entry}}}"#
        );
        let body: Body = serde_json::from_str(&text).unwrap();
        let draft = BodyDraft::from_body(Some(&body));
        assert_eq!(draft.kind, BodyKind::Raw);
        assert_eq!(draft.to_body(), Some(body));
    }
}

#[test]
fn samples_replace_only_untouched_text() {
    let mut draft = address_draft();
    assert_eq!(draft.raw, ADDRESS_SAMPLE);
    draft.choose_proto_message(&schema(), "shop.v1.Customer");
    assert!(draft.raw.contains("fullName"));
    draft.raw = "{\"id\": {{id}}}".to_string();
    draft.choose_proto_message(&schema(), ADDRESS);
    assert_eq!(draft.raw, "{\"id\": {{id}}}");
    assert!(draft.insert_proto_sample(&schema()));
    assert_eq!(draft.raw, ADDRESS_SAMPLE);
}

#[test]
fn a_new_schema_keeps_the_message_it_also_defines() {
    let mut draft = address_draft();
    draft.adopt_proto_schema(&schema());
    assert_eq!(draft.protobuf.message, ADDRESS);
    draft.protobuf.message = "shop.v1.Gone".to_string();
    draft.adopt_proto_schema(&schema());
    assert_eq!(draft.protobuf.message, "");
    draft.choose_proto_message(&schema(), "shop.v1.Customer");
    assert!(draft.raw.contains("fullName"));
}

const GREETER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/protobuf/greeter.proto"
);

fn grpc_draft() -> (BodyDraft, ProtoSchema) {
    let schema = ProtoSchema::load(Path::new(GREETER)).unwrap();
    let mut draft = BodyDraft::default();
    draft.switch_to(BodyKind::Grpc);
    draft.attach_file(FileSlot::ProtoSchema, GREETER.to_string());
    draft.adopt_proto_schema(&schema);
    (draft, schema)
}

#[test]
fn a_method_brings_its_message_and_sample() {
    let (mut draft, schema) = grpc_draft();
    assert!(!draft.is_proto_target_chosen(&schema));
    let collect = schema.method("hello.v1.Greeter/Collect").unwrap();
    draft.choose_proto_method(&schema, collect);
    assert_eq!(draft.protobuf.message, "hello.v1.HelloRequest");
    assert_eq!(draft.raw, "[\n  {\n    \"name\": \"\"\n  }\n]");
    assert_eq!(draft.proto_mismatch(&schema), None);

    let hello = schema.method("hello.v1.Greeter/SayHello").unwrap();
    draft.choose_proto_method(&schema, hello);
    assert_eq!(draft.raw, "{\n  \"name\": \"\"\n}");
    draft.raw = "[]".to_string();
    assert!(draft.proto_mismatch(&schema).is_some());
}

#[test]
fn a_grpc_body_is_saved_as_raw_json_and_reopens_as_grpc() {
    let (mut draft, schema) = grpc_draft();
    let hello = schema.method("hello.v1.Greeter/SayHello").unwrap();
    draft.choose_proto_method(&schema, hello);
    let body = draft.to_body().unwrap();
    assert_eq!(body.extra["protobuf"]["method"], hello.path.as_str());
    let mut reopened = BodyDraft::from_body(Some(&body));
    assert_eq!(reopened.kind, BodyKind::Grpc);
    assert_eq!(reopened.chosen_proto_method(&schema), Some(hello));

    reopened.switch_to(BodyKind::Protobuf);
    let body = reopened.to_body().unwrap();
    assert_eq!(body.extra["protobuf"].get("method"), None);
    assert_eq!(BodyDraft::from_body(Some(&body)).kind, BodyKind::Protobuf);
    reopened.switch_to(BodyKind::Grpc);
    assert_eq!(reopened.chosen_proto_method(&schema), Some(hello));
}
