pub(super) mod time;

use serde_json::Number;

use super::error::DecodeError;
use super::schema::{Enumeration, FieldType, Scalar};
use super::wire::{WireProblem, WireReader, WireValue};
use crate::encoding::base64_encode;
use crate::json_tree::JsonNode;

pub(super) const PACKAGE: &str = "google.protobuf.";
const EMPTY: &str = "Empty";
pub(super) const NULL_ENUM: &str = "google.protobuf.NullValue";
pub(super) const WRAPPER_SUFFIX: &str = "Value";
pub(super) const NOT_A_NUMBER: &str = "NaN";
pub(super) const INFINITY: &str = "Infinity";
pub(super) const NEGATIVE_INFINITY: &str = "-Infinity";
pub(super) const PATH_SEPARATOR: &str = ",";

pub fn is_special(message: &str) -> bool {
    message
        .strip_prefix(PACKAGE)
        .is_some_and(|known| known != EMPTY)
}

pub fn is_empty(message: &str) -> bool {
    message.strip_prefix(PACKAGE) == Some(EMPTY)
}

pub fn canonical(
    message: &str,
    entries: Vec<(String, JsonNode)>,
    absent: impl Fn() -> JsonNode,
) -> JsonNode {
    let Some(known) = message.strip_prefix(PACKAGE) else {
        return JsonNode::Object(entries);
    };
    match known {
        "Timestamp" => time::timestamp(entries),
        "Duration" => time::duration(entries),
        "FieldMask" => field_mask(entries),
        "Struct" => only_value(entries).unwrap_or(JsonNode::Object(Vec::new())),
        "ListValue" => only_value(entries).unwrap_or(JsonNode::Array(Vec::new())),
        "Value" => only_value(entries).unwrap_or(JsonNode::Null),
        wrapper if wrapper.ends_with(WRAPPER_SUFFIX) => only_value(entries).unwrap_or_else(absent),
        _ => JsonNode::Object(entries),
    }
}

fn only_value(entries: Vec<(String, JsonNode)>) -> Option<JsonNode> {
    entries.into_iter().next().map(|(_, value)| value)
}

fn field_mask(entries: Vec<(String, JsonNode)>) -> JsonNode {
    let paths = only_value(entries).unwrap_or(JsonNode::Null);
    let paths: Vec<String> = paths
        .children()
        .filter_map(JsonNode::as_text)
        .map(super::schema::lower_camel)
        .collect();
    JsonNode::String(paths.join(PATH_SEPARATOR))
}

pub fn map_key(key: JsonNode) -> String {
    match key {
        JsonNode::String(text) => text,
        other => other.to_text(false),
    }
}

pub fn enum_value(enumeration: &Enumeration, number: i32) -> JsonNode {
    match enumeration.name_of(number) {
        Some(_) if enumeration.name == NULL_ENUM => JsonNode::Null,
        Some(name) => JsonNode::String(name.to_string()),
        None => JsonNode::Number(number.into()),
    }
}

pub fn scalar(scalar: Scalar, value: WireValue) -> Result<JsonNode, DecodeError> {
    Ok(match value {
        WireValue::Varint(number) => return varint(scalar, number),
        WireValue::Fixed32(bytes) => return fixed32(scalar, bytes),
        WireValue::Fixed64(bytes) => return fixed64(scalar, bytes),
        WireValue::Delimited(bytes) if scalar == Scalar::Bytes => {
            JsonNode::String(base64_encode(bytes))
        }
        WireValue::Delimited(bytes) if scalar == Scalar::String => {
            let text = std::str::from_utf8(bytes).map_err(|_| DecodeError::NotText {
                field: String::new(),
            })?;
            JsonNode::String(text.to_string())
        }
        _ => return Err(DecodeError::mismatch()),
    })
}

pub fn default_scalar(scalar: Scalar) -> JsonNode {
    match scalar {
        Scalar::Bool => JsonNode::Bool(false),
        Scalar::String | Scalar::Bytes => JsonNode::String(String::new()),
        Scalar::Double | Scalar::Float => float(0.0),
        Scalar::Int64 | Scalar::Uint64 | Scalar::Sint64 | Scalar::Fixed64 | Scalar::Sfixed64 => {
            wide(0)
        }
        _ => JsonNode::Number(0.into()),
    }
}

pub fn packed_element<'a>(
    field_type: FieldType,
    reader: &mut WireReader<'a>,
) -> Result<WireValue<'a>, WireProblem> {
    let FieldType::Scalar(scalar) = field_type else {
        return reader.varint().map(WireValue::Varint);
    };
    match scalar {
        Scalar::Float | Scalar::Fixed32 | Scalar::Sfixed32 => {
            reader.array().map(WireValue::Fixed32)
        }
        Scalar::Double | Scalar::Fixed64 | Scalar::Sfixed64 => {
            reader.array().map(WireValue::Fixed64)
        }
        _ => reader.varint().map(WireValue::Varint),
    }
}

impl FieldType {
    pub(super) fn can_be_packed(self) -> bool {
        match self {
            FieldType::Scalar(scalar) => !scalar.is_length_delimited(),
            FieldType::Enum(_) => true,
            FieldType::Message(_) => false,
        }
    }
}

fn varint(scalar: Scalar, number: u64) -> Result<JsonNode, DecodeError> {
    Ok(match scalar {
        Scalar::Int32 => JsonNode::Number((number as i32).into()),
        Scalar::Uint32 => JsonNode::Number((number as u32).into()),
        Scalar::Sint32 => JsonNode::Number((zigzag(u64::from(number as u32)) as i32).into()),
        Scalar::Int64 => wide(number as i64),
        Scalar::Uint64 => wide(number),
        Scalar::Sint64 => wide(zigzag(number)),
        Scalar::Bool => JsonNode::Bool(number != 0),
        _ => return Err(DecodeError::mismatch()),
    })
}

fn fixed32(scalar: Scalar, bytes: [u8; 4]) -> Result<JsonNode, DecodeError> {
    Ok(match scalar {
        Scalar::Float => shortest_float(f32::from_le_bytes(bytes)),
        Scalar::Fixed32 => JsonNode::Number(u32::from_le_bytes(bytes).into()),
        Scalar::Sfixed32 => JsonNode::Number(i32::from_le_bytes(bytes).into()),
        _ => return Err(DecodeError::mismatch()),
    })
}

fn fixed64(scalar: Scalar, bytes: [u8; 8]) -> Result<JsonNode, DecodeError> {
    Ok(match scalar {
        Scalar::Double => float(f64::from_le_bytes(bytes)),
        Scalar::Fixed64 => wide(u64::from_le_bytes(bytes)),
        Scalar::Sfixed64 => wide(i64::from_le_bytes(bytes)),
        _ => return Err(DecodeError::mismatch()),
    })
}

fn zigzag(number: u64) -> i64 {
    (number >> 1) as i64 ^ -((number & 1) as i64)
}

fn wide(number: impl ToString) -> JsonNode {
    JsonNode::String(number.to_string())
}

fn shortest_float(value: f32) -> JsonNode {
    float(value.to_string().parse().unwrap_or(f64::from(value)))
}

fn float(value: f64) -> JsonNode {
    match Number::from_f64(value) {
        Some(number) => JsonNode::Number(number),
        None if value.is_nan() => JsonNode::String(NOT_A_NUMBER.to_string()),
        None if value > 0.0 => JsonNode::String(INFINITY.to_string()),
        None => JsonNode::String(NEGATIVE_INFINITY.to_string()),
    }
}
