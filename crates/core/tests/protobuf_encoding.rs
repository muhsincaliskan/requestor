mod proto_support;

use proto_support::{customer_schema, fixture, load_text, CUSTOMER};
use requestor_core::json_tree::JsonNode;
use requestor_core::protobuf::ProtoSchema;
use serde_json::Value;

const TIMES: &str = "syntax = \"proto3\";
    import \"google/protobuf/timestamp.proto\";
    import \"google/protobuf/duration.proto\";
    message A { google.protobuf.Timestamp t = 1; google.protobuf.Duration d = 2; }";

fn encoded(schema: &ProtoSchema, message: &str, json: &str) -> Vec<u8> {
    schema
        .encode(message, JsonNode::parse(json).unwrap())
        .unwrap()
}

fn refusal(schema: &ProtoSchema, message: &str, json: &str) -> String {
    schema
        .encode(message, JsonNode::parse(json).unwrap())
        .unwrap_err()
        .to_string()
}

fn read_back(schema: &ProtoSchema, message: &str, json: &str) -> String {
    let body = encoded(schema, message, json);
    let decoded = schema.decode(message, &body).unwrap();
    assert_eq!(decoded.unknown_fields, 0);
    decoded.json.to_text(false)
}

#[test]
fn every_kind_of_field_survives_the_way_out_and_back() {
    let schema = customer_schema();
    let text = String::from_utf8(fixture("customer.json")).unwrap();
    let expected: Value = serde_json::from_str(&text).unwrap();
    let actual: Value = serde_json::from_str(&read_back(&schema, CUSTOMER, &text)).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn bytes_match_the_ones_of_the_official_library() {
    let schema = customer_schema();
    let official = fixture("customer.bin");
    let json = schema.decode(CUSTOMER, &official).unwrap().json;
    let JsonNode::Object(mut entries) = json else {
        panic!("expected an object");
    };
    entries.retain(|(name, _)| name != "zero");
    let mut without_zero_wrapper = official.clone();
    let wrapper = [0xe2, 0x01, 0x00];
    let position = official
        .windows(wrapper.len())
        .position(|bytes| bytes == wrapper)
        .unwrap();
    without_zero_wrapper.drain(position..position + wrapper.len());
    let encoded = schema.encode(CUSTOMER, JsonNode::Object(entries)).unwrap();
    assert_eq!(encoded, without_zero_wrapper);
}

#[test]
fn fields_are_accepted_under_both_of_their_names() {
    let schema = customer_schema();
    let camel = encoded(&schema, CUSTOMER, r#"{"fullName":"Ada"}"#);
    let original = encoded(&schema, CUSTOMER, r#"{"full_name":"Ada"}"#);
    assert_eq!(camel, [0x12, 0x03, b'A', b'd', b'a']);
    assert_eq!(camel, original);
}

#[test]
fn lists_are_packed_as_the_syntax_says() {
    for (text, expected) in [
        (
            "syntax = \"proto3\"; message A { repeated int32 n = 1; }",
            &[0x0a, 2, 1, 2][..],
        ),
        (
            "syntax = \"proto2\"; message A { repeated int32 n = 1; }",
            &[0x08, 1, 0x08, 2],
        ),
        (
            "message A { repeated int32 n = 1 [packed = true]; }",
            &[0x0a, 2, 1, 2],
        ),
        (
            "edition = \"2023\"; message A { repeated int32 n = 1; }",
            &[0x0a, 2, 1, 2],
        ),
        (
            "syntax = \"proto3\"; message A { repeated int32 n = 1 [packed = false]; }",
            &[0x08, 1, 0x08, 2],
        ),
    ] {
        let schema = load_text(text).unwrap();
        assert_eq!(encoded(&schema, "A", r#"{"n":[1,2]}"#), expected, "{text}");
        assert!(encoded(&schema, "A", r#"{"n":[]}"#).is_empty());
    }
}

#[test]
fn groups_are_written_between_their_marks() {
    let schema =
        load_text("message A { repeated group Row = 2 { optional string name = 3; } }").unwrap();
    assert_eq!(
        encoded(&schema, "A", r#"{"row":[{"name":"x"},{}]}"#),
        [0x13, 0x1a, 0x01, b'x', 0x14, 0x13, 0x14]
    );
}

#[test]
fn null_leaves_a_field_out_except_where_null_is_a_value() {
    let schema = customer_schema();
    assert!(encoded(
        &schema,
        CUSTOMER,
        r#"{"id":null,"address":null,"email":null}"#
    )
    .is_empty());
    let any_value = load_text(
        "import \"google/protobuf/struct.proto\"; message A { google.protobuf.Value v = 1; }",
    )
    .unwrap();
    assert_eq!(read_back(&any_value, "A", r#"{"v":null}"#), r#"{"v":null}"#);
}

#[test]
fn numbers_are_accepted_as_text_and_checked_for_their_range() {
    let schema = customer_schema();
    assert_eq!(
        read_back(&schema, CUSTOMER, r#"{"id":"5","big":7,"scores":[1e2]}"#),
        r#"{"id":5,"big":"7","scores":[100]}"#
    );
    assert_eq!(
        refusal(&schema, CUSTOMER, r#"{"id":2147483648}"#),
        "id: expected a whole number that fits 32 bits"
    );
    assert_eq!(
        refusal(&schema, CUSTOMER, r#"{"huge":-1}"#),
        "huge: expected a whole number from 0 that fits 64 bits"
    );
    assert_eq!(
        refusal(&schema, CUSTOMER, r#"{"scores":[1,2.5]}"#),
        "scores[1]: expected a whole number that fits 32 bits"
    );
}

#[test]
fn a_refusal_names_the_field_and_the_reason() {
    let schema = customer_schema();
    for (json, expected) in [
        (
            r#"{"parent":{"nmae":"x"}}"#,
            "parent.nmae: shop.v1.Customer has no such field",
        ),
        (
            r#"{"tier":"GOLD"}"#,
            "tier: GOLD is not a value of shop.v1.Tier",
        ),
        (
            r#"{"email":"a","phone":"b"}"#,
            "phone: only one of this and email can be set",
        ),
        (
            r#"{"others":[{"city":5}]}"#,
            "others[0].city: expected text in quotes",
        ),
        (r#"{"tags":"x"}"#, "tags: expected a list"),
        (
            r#"{"branches":{"x":{}}}"#,
            "branches.x: expected a whole number that fits 32 bits",
        ),
        (
            r#"{"avatar":"%"}"#,
            "avatar: expected Base64 text in quotes",
        ),
        (
            r#"{"detail":{"@type":"t/Gone"}}"#,
            "detail: Gone is not defined in the schema",
        ),
        (
            r#"{"rate":1e39}"#,
            "rate: expected a number that fits a float",
        ),
        (
            r#"{"fullName":"a","full_name":"b"}"#,
            "full_name: the same field is set twice",
        ),
        (r#"[]"#, "expected an object"),
    ] {
        assert_eq!(refusal(&schema, CUSTOMER, json), expected);
    }
    assert_eq!(
        refusal(&schema, "Gone", "{}"),
        "Gone is not defined in the schema"
    );
}

#[test]
fn times_are_read_with_fractions_and_zones() {
    let schema = load_text(TIMES).unwrap();
    for (written, expected) in [
        (
            r#"{"t":"2027-01-31T12:30:00+03:00"}"#,
            r#"{"t":"2027-01-31T09:30:00Z"}"#,
        ),
        (
            r#"{"t":"1969-12-31T23:59:59.5Z"}"#,
            r#"{"t":"1969-12-31T23:59:59.500Z"}"#,
        ),
        (r#"{"d":"-0.000000001s"}"#, r#"{"d":"-0.000000001s"}"#),
        (r#"{"d":{"seconds":3}}"#, r#"{"d":"3s"}"#),
    ] {
        assert_eq!(read_back(&schema, "A", written), expected);
    }
    for faulty in [
        "2027-02-30T00:00:00Z",
        "2027-01-01",
        "2027-01-01T25:00:00Z",
        "2027-01-01T00:00:00",
        "2027-01-01T00:00:00.Z",
        "ığüşöçığüşöçığüşöç",
        "",
    ] {
        let json = format!("{{\"t\":\"{faulty}\"}}");
        assert!(refusal(&schema, "A", &json).starts_with("t: expected a time"));
    }
    for faulty in [
        "5",
        "s",
        "-s",
        "1.s",
        "1.0000000001s",
        "99999999999999999999s",
        "--1s",
    ] {
        let json = format!("{{\"d\":\"{faulty}\"}}");
        assert!(refusal(&schema, "A", &json).starts_with("d: expected a duration"));
    }
}

#[test]
fn an_empty_message_inside_any_is_accepted_with_and_without_a_value() {
    let schema = customer_schema();
    for content in ["", ",\"value\":{}"] {
        let json = format!("{{\"detail\":{{\"@type\":\"t/google.protobuf.Empty\"{content}}}}}");
        assert_eq!(
            read_back(&schema, CUSTOMER, &json),
            r#"{"detail":{"@type":"t/google.protobuf.Empty"}}"#
        );
    }
}

#[test]
fn maps_take_every_kind_of_key() {
    let schema = load_text(
        "syntax = \"proto3\"; message A { map<bool, string> b = 1; map<int64, int32> n = 2; }",
    )
    .unwrap();
    let json = r#"{"b":{"true":"x"},"n":{"-4":1}}"#;
    assert_eq!(read_back(&schema, "A", json), json);
}

#[test]
fn a_sample_shows_every_field_and_can_be_sent_as_it_is() {
    let schema = customer_schema();
    let sample = schema.sample(CUSTOMER).unwrap();
    for field in ["id", "fullName", "email", "createdAt", "stock", "mask"] {
        assert!(sample.member(field).is_some(), "{field}");
    }
    assert!(sample.member("phone").is_none());
    assert!(sample.member("parent").is_none());
    assert_eq!(
        sample.member("others").unwrap().to_text(false),
        r#"[{"city":"","line":""}]"#
    );
    assert!(schema.encode(CUSTOMER, sample).is_ok());
    assert!(schema.sample("Gone").is_none());
}

#[test]
fn a_sample_of_an_explosive_schema_stays_small() {
    let levels = 12;
    let mut text = String::from("syntax = \"proto3\"; message M0 { int32 x = 1; }");
    for level in 1..levels {
        let inner = level - 1;
        text.push_str(&format!(
            "message M{level} {{ M{inner} a = 1; M{inner} b = 2; M{inner} c = 3; M{inner} d = 4; }}"
        ));
    }
    let schema = load_text(&text).unwrap();
    let sample = schema.sample("M11").unwrap();
    assert!(sample.descendants().len() < 1000);
}
