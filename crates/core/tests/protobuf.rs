use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use requestor_core::protobuf::{ProtoSchema, SchemaError};
use serde_json::Value;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/protobuf");
const CUSTOMER: &str = "shop.v1.Customer";

struct Folder(PathBuf);

impl Folder {
    fn with(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("requestor-proto-{}-{unique}", std::process::id()));
        for (name, text) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Folder(root)
    }

    fn load(&self, name: &str) -> Result<ProtoSchema, SchemaError> {
        ProtoSchema::load(&self.0.join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn load_text(text: &str) -> Result<ProtoSchema, SchemaError> {
    Folder::with(&[("schema.proto", text)]).load("schema.proto")
}

fn load_error(text: &str) -> String {
    load_text(text).unwrap_err().to_string()
}

fn fixture(name: &str) -> Vec<u8> {
    fs::read(Path::new(FIXTURES).join(name)).unwrap()
}

fn customer_schema() -> ProtoSchema {
    ProtoSchema::load(&Path::new(FIXTURES).join("customer.proto")).unwrap()
}

fn decode_error(schema: &ProtoSchema, message: &str, body: &[u8]) -> String {
    schema.decode(message, body).unwrap_err().to_string()
}

#[test]
fn a_body_written_by_the_official_library_reads_as_its_json() {
    let decoded = customer_schema()
        .decode(CUSTOMER, &fixture("customer.bin"))
        .unwrap();
    let expected: Value = serde_json::from_slice(&fixture("customer.json")).unwrap();
    let actual: Value = serde_json::from_str(&decoded.json.to_text(true)).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(decoded.unknown_fields, 0);
}

#[test]
fn turkish_text_is_written_as_is_in_indented_json() {
    let decoded = customer_schema()
        .decode("shop.v1.Customer.Address", "\u{a}\u{9}İstanbul".as_bytes())
        .unwrap();
    assert_eq!(decoded.json.to_text(true), "{\n  \"city\": \"İstanbul\"\n}");
}

#[test]
fn the_messages_of_the_chosen_file_are_offered() {
    assert_eq!(
        customer_schema().message_names(),
        [CUSTOMER, "shop.v1.Customer.Address"]
    );
}

#[test]
fn fields_missing_from_the_schema_are_counted() {
    let schema = load_text("syntax = \"proto3\"; message A { int32 id = 1; }").unwrap();
    let decoded = schema.decode("A", &[0x08, 0x01, 0x10, 0x05]).unwrap();
    assert_eq!(decoded.json.to_text(false), r#"{"id":1}"#);
    assert_eq!(decoded.unknown_fields, 1);
}

#[test]
fn proto2_groups_and_extensions_are_understood() {
    let schema = load_text(
        "syntax = \"proto2\";
        message A {
          required int32 id = 1 [default = -1];
          repeated group Row = 2 { optional string name = 3; }
          extensions 100 to max;
        }
        extend A { optional int32 more = 100; }",
    )
    .unwrap();
    let body = [0x08, 0x02, 0x13, 0x1a, 0x01, b'x', 0x14, 0x13, 0x14];
    let decoded = schema.decode("A", &body).unwrap();
    assert_eq!(
        decoded.json.to_text(false),
        r#"{"id":2,"row":[{"name":"x"},{}]}"#
    );
}

#[test]
fn imports_are_found_from_the_parent_folders() {
    let folder = Folder::with(&[
        (
            "api/shop/order.proto",
            "syntax = \"proto3\"; package shop; import \"common/money.proto\"; message Order { common.Money total = 1; }",
        ),
        (
            "api/common/money.proto",
            "syntax = \"proto3\"; package common; message Money { int32 units = 1; }",
        ),
    ]);
    let schema = folder.load("api/shop/order.proto").unwrap();
    assert_eq!(schema.message_names(), ["shop.Order", "common.Money"]);
    let decoded = schema
        .decode("shop.Order", &[0x0a, 0x02, 0x08, 0x05])
        .unwrap();
    assert_eq!(decoded.json.to_text(false), r#"{"total":{"units":5}}"#);
}

#[test]
fn a_missing_import_only_matters_when_its_types_are_used() {
    let unused = "import \"google/api/annotations.proto\"; message A { int32 id = 1; }";
    assert!(load_text(unused).is_ok());

    let used = "import \"common/money.proto\"; message A { common.Money total = 1; }";
    assert_eq!(
        load_error(used),
        "A.total uses common.Money, which is not defined. Not found next to the schema: common/money.proto"
    );
}

#[test]
fn a_faulty_schema_names_the_file_and_line() {
    assert_eq!(
        load_error("syntax = \"proto3\";\nmessage A {\n  int32 id 1;\n}"),
        "schema.proto, line 3: expected \"=\", found \"1\""
    );
    assert_eq!(
        load_error("message A {\n  int32 id = 1;"),
        "schema.proto, line 2: expected \"}\", found the end of the file"
    );
    assert_eq!(
        load_error("{\"not\": \"proto\"}"),
        "schema.proto, line 1: expected a message, enum or import, found \"{\""
    );
}

#[test]
fn a_schema_that_cannot_describe_a_body_is_refused() {
    assert_eq!(
        load_error("message A { Missing b = 1; }"),
        "A.b uses Missing, which is not defined"
    );
    assert_eq!(
        load_error("message A { int32 a = 1; int32 b = 1; }"),
        "A uses field number 1 more than once"
    );
    assert_eq!(
        load_error("message A {} message A {}"),
        "A is defined more than once"
    );
    assert_eq!(
        load_error("enum E { X = 0; }"),
        "schema.proto defines no message"
    );
    let missing = Folder::with(&[]).load("gone.proto").unwrap_err();
    assert!(missing.to_string().starts_with("cannot read gone.proto: "));
}

#[test]
fn a_body_that_does_not_match_says_which_field_is_wrong() {
    let schema = load_text(
        "syntax = \"proto3\"; message A { B b = 1; } message B { string name = 1; int32 n = 2; }",
    )
    .unwrap();
    assert_eq!(
        decode_error(&schema, "A", &[0x0a, 0x02, 0x08, 0x05]),
        "b.name does not match the schema"
    );
    assert_eq!(
        decode_error(&schema, "A", &[0x0a, 0x03, 0x0a, 0x01, 0xff]),
        "b.name is not valid UTF-8 text"
    );
    assert_eq!(
        decode_error(&schema, "B", &[0x0a, 0x05, b'a']),
        "the body ends in the middle of a field"
    );
    assert_eq!(
        decode_error(&schema, "B", b"\x07"),
        "the body is not protobuf data"
    );
    assert_eq!(
        decode_error(&schema, "C", &[]),
        "C is not defined in the schema"
    );
}

#[test]
fn endless_nesting_is_refused() {
    let schema = load_text("message A { A a = 1; }").unwrap();
    let body = (0..300).fold(Vec::new(), |inner: Vec<u8>, _| {
        let mut outer = vec![0x0a];
        let mut length = inner.len();
        while length > 0x7f {
            outer.push(length as u8 | 0x80);
            length >>= 7;
        }
        outer.push(length as u8);
        outer.extend(inner);
        outer
    });
    assert!(decode_error(&schema, "A", &body).ends_with("is nested too deeply"));
}

#[test]
fn impossible_times_keep_their_parts() {
    let schema = load_text(
        "import \"google/protobuf/duration.proto\"; message A { google.protobuf.Duration d = 1; }",
    )
    .unwrap();
    let body = [0x0a, 0x06, 0x10, 0xff, 0xff, 0xff, 0xff, 0x07];
    let decoded = schema.decode("A", &body).unwrap();
    assert_eq!(decoded.json.to_text(false), r#"{"d":{"nanos":2147483647}}"#);
}

#[test]
fn damaged_bodies_never_panic() {
    let schema = customer_schema();
    let intact = fixture("customer.bin");
    for position in 0..intact.len() {
        let _ = schema.decode(CUSTOMER, &intact[..position]);
        for flip in [0x01, 0x7f, 0x80, 0xff] {
            let mut damaged = intact.clone();
            damaged[position] ^= flip;
            let _ = schema.decode(CUSTOMER, &damaged);
        }
    }
}

#[test]
fn schemas_nested_without_end_are_refused() {
    let depth = 50_000;
    let text = format!("{}{}", "message A{".repeat(depth), "}".repeat(depth));
    assert!(load_error(&text).contains("expected at most"));
}

#[test]
fn a_body_with_too_many_values_is_refused() {
    let schema = load_text("message A { repeated int32 a = 1; }").unwrap();
    let values = 2_000_000_u32;
    let mut packed = vec![0x0a, 0x80, 0x89, 0x7a];
    packed.resize(packed.len() + values as usize, 0x01);
    let unpacked = [0x08, 0x01].repeat(values as usize);
    for body in [packed, unpacked] {
        assert!(decode_error(&schema, "A", &body).contains("too many to show"));
    }
}

#[test]
fn a_well_known_type_inside_any_goes_under_value() {
    let schema =
        load_text("import \"google/protobuf/any.proto\"; message A { google.protobuf.Any d = 1; }")
            .unwrap();
    let address = b"t/google.protobuf.Duration";
    let mut any = vec![0x0a, address.len() as u8];
    any.extend(address);
    any.extend([0x12, 0x02, 0x08, 0x05]);
    let mut nested = vec![0x0a, 21];
    nested.extend(b"t/google.protobuf.Any");
    nested.extend([0x12, any.len() as u8]);
    nested.extend(&any);
    let mut body = vec![0x0a, nested.len() as u8];
    body.extend(&nested);
    assert_eq!(
        schema.decode("A", &body).unwrap().json.to_text(false),
        r#"{"d":{"@type":"t/google.protobuf.Any","value":{"@type":"t/google.protobuf.Duration","value":"5s"}}}"#
    );
}

#[test]
fn edition_2024_visibility_is_accepted() {
    let schema = load_text(
        "edition = \"2024\"; export message M { local enum E { Z = 0; } E e = 1; } local enum F { Y = 0; }",
    )
    .unwrap();
    assert_eq!(schema.message_names(), ["M"]);
}

#[test]
fn a_well_known_file_can_be_the_schema_itself() {
    let schema = load_text(
        "package google.protobuf; message Duration { int64 seconds = 1; int32 nanos = 2; }",
    )
    .unwrap();
    let decoded = schema
        .decode("google.protobuf.Duration", &[0x08, 0x05])
        .unwrap();
    assert_eq!(decoded.json.to_text(false), "\"5s\"");
}

#[test]
fn only_the_own_json_name_option_renames_a_field() {
    let schema = load_text(
        "message A { int32 a = 1 [(o).json_name = \"x\", deprecated = true]; int32 b = 2 [json_name = \"c\" 'd']; }",
    )
    .unwrap();
    let decoded = schema.decode("A", &[0x08, 0x01, 0x10, 0x02]).unwrap();
    assert_eq!(decoded.json.to_text(false), r#"{"a":1,"cd":2}"#);
}
