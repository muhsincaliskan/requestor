mod time;

use super::error::EncodeProblem;
use super::json_form::{
    INFINITY, NEGATIVE_INFINITY, NOT_A_NUMBER, NULL_ENUM, PACKAGE, PATH_SEPARATOR, WRAPPER_SUFFIX,
};
use super::schema::{Enumeration, Field, FieldType, Scalar};
use super::wire_writer::WireContent;
use crate::encoding::base64_decode;
use crate::json_tree::JsonNode;

const ANY_VALUE: &str = "google.protobuf.Value";
const NUMBER: &str = "a number";
const SHORT_FLOAT: &str = "a number that fits a float";
const INT32: &str = "a whole number that fits 32 bits";
const UINT32: &str = "a whole number from 0 that fits 32 bits";
const INT64: &str = "a whole number that fits 64 bits";
const UINT64: &str = "a whole number from 0 that fits 64 bits";
const BOOL: &str = "true or false";
const TEXT: &str = "text in quotes";
const BASE64: &str = "Base64 text in quotes";
const ENUM: &str = "the name or number of an enum value";
const TRUE: &str = "true";
const FALSE: &str = "false";

pub fn is_any_value(message: &str) -> bool {
    message == ANY_VALUE
}

pub fn plain(message: &str, json: JsonNode) -> Result<JsonNode, EncodeProblem> {
    let Some(known) = message.strip_prefix(PACKAGE) else {
        return Ok(json);
    };
    Ok(match (known, json) {
        ("Timestamp", JsonNode::String(text)) => time::timestamp(&text)?,
        ("Duration", JsonNode::String(text)) => time::duration(&text)?,
        ("FieldMask", JsonNode::String(text)) => wrapped("paths", field_paths(&text)),
        ("Struct", json @ JsonNode::Object(_)) => wrapped("fields", json),
        ("ListValue", json @ JsonNode::Array(_)) => wrapped("values", json),
        ("Value", json) => wrapped(value_member(&json), json),
        ("Struct" | "ListValue" | "Any" | "Empty", json) => json,
        (wrapper, json) if wrapper.ends_with(WRAPPER_SUFFIX) => wrapped("value", json),
        (_, json) => json,
    })
}

fn wrapped(member: &str, json: JsonNode) -> JsonNode {
    JsonNode::Object(vec![(member.to_string(), json)])
}

fn value_member(json: &JsonNode) -> &'static str {
    match json {
        JsonNode::Null => "nullValue",
        JsonNode::Bool(_) => "boolValue",
        JsonNode::Number(_) => "numberValue",
        JsonNode::String(_) => "stringValue",
        JsonNode::Array(_) => "listValue",
        JsonNode::Object(_) => "structValue",
    }
}

fn field_paths(text: &str) -> JsonNode {
    let paths = text
        .split(PATH_SEPARATOR)
        .filter(|path| !path.is_empty())
        .map(|path| JsonNode::String(snake_case(path)))
        .collect();
    JsonNode::Array(paths)
}

fn snake_case(path: &str) -> String {
    let mut snake = String::with_capacity(path.len());
    for character in path.chars() {
        if character.is_ascii_uppercase() {
            snake.push('_');
        }
        snake.push(character.to_ascii_lowercase());
    }
    snake
}

pub fn map_key(key: &str, entry: &[Field]) -> JsonNode {
    let is_bool = entry
        .first()
        .is_some_and(|field| field.field_type == FieldType::Scalar(Scalar::Bool));
    match key {
        TRUE if is_bool => JsonNode::Bool(true),
        FALSE if is_bool => JsonNode::Bool(false),
        _ => JsonNode::String(key.to_string()),
    }
}

pub fn enum_number(
    enumeration: &Enumeration,
    json: &JsonNode,
) -> Result<WireContent, EncodeProblem> {
    let number = match json {
        JsonNode::Null if enumeration.name == NULL_ENUM => enumeration.default_number(),
        JsonNode::String(name) => {
            enumeration
                .number_of(name)
                .ok_or_else(|| EncodeProblem::UnknownValue {
                    value: name.clone(),
                    enumeration: enumeration.name.clone(),
                })?
        }
        JsonNode::Number(_) => whole(json, ENUM)?,
        _ => return Err(EncodeProblem::Expected(ENUM)),
    };
    Ok(signed(number.into()))
}

pub fn scalar(scalar: Scalar, json: JsonNode) -> Result<WireContent, EncodeProblem> {
    Ok(match scalar {
        Scalar::Double => WireContent::Fixed64(float(&json)?.to_le_bytes()),
        Scalar::Float => WireContent::Fixed32(short_float(&json)?.to_le_bytes()),
        Scalar::Int32 => signed(whole::<i32>(&json, INT32)?.into()),
        Scalar::Int64 => signed(whole(&json, INT64)?),
        Scalar::Uint32 => WireContent::Varint(whole::<u32>(&json, UINT32)?.into()),
        Scalar::Uint64 => WireContent::Varint(whole(&json, UINT64)?),
        Scalar::Sint32 => zigzag(whole::<i32>(&json, INT32)?.into()),
        Scalar::Sint64 => zigzag(whole(&json, INT64)?),
        Scalar::Fixed32 => WireContent::Fixed32(whole::<u32>(&json, UINT32)?.to_le_bytes()),
        Scalar::Fixed64 => WireContent::Fixed64(whole::<u64>(&json, UINT64)?.to_le_bytes()),
        Scalar::Sfixed32 => WireContent::Fixed32(whole::<i32>(&json, INT32)?.to_le_bytes()),
        Scalar::Sfixed64 => WireContent::Fixed64(whole::<i64>(&json, INT64)?.to_le_bytes()),
        Scalar::Bool | Scalar::String | Scalar::Bytes => return worded(scalar, json),
    })
}

fn worded(scalar: Scalar, json: JsonNode) -> Result<WireContent, EncodeProblem> {
    match (scalar, json) {
        (Scalar::Bool, JsonNode::Bool(value)) => Ok(WireContent::Varint(value.into())),
        (Scalar::String, JsonNode::String(text)) => Ok(WireContent::Delimited(text.into_bytes())),
        (Scalar::Bytes, JsonNode::String(text)) => base64_decode(&text)
            .map(WireContent::Delimited)
            .ok_or(EncodeProblem::Expected(BASE64)),
        (Scalar::Bool, _) => Err(EncodeProblem::Expected(BOOL)),
        (Scalar::Bytes, _) => Err(EncodeProblem::Expected(BASE64)),
        _ => Err(EncodeProblem::Expected(TEXT)),
    }
}

fn whole<T: TryFrom<i128>>(json: &JsonNode, expected: &'static str) -> Result<T, EncodeProblem> {
    let number = match json {
        JsonNode::Number(number) => number.as_i128().or_else(|| whole_float(number.as_f64()?)),
        JsonNode::String(text) => text.parse().ok(),
        _ => None,
    };
    number
        .and_then(|number| T::try_from(number).ok())
        .ok_or(EncodeProblem::Expected(expected))
}

fn whole_float(number: f64) -> Option<i128> {
    (number.fract() == 0.0).then_some(number as i128)
}

fn float(json: &JsonNode) -> Result<f64, EncodeProblem> {
    let number = match json {
        JsonNode::Number(number) => number.as_f64(),
        JsonNode::String(text) => match text.as_str() {
            NOT_A_NUMBER => Some(f64::NAN),
            INFINITY => Some(f64::INFINITY),
            NEGATIVE_INFINITY => Some(f64::NEG_INFINITY),
            digits => digits
                .parse()
                .ok()
                .filter(|number: &f64| number.is_finite()),
        },
        _ => None,
    };
    number.ok_or(EncodeProblem::Expected(NUMBER))
}

fn short_float(json: &JsonNode) -> Result<f32, EncodeProblem> {
    let number = float(json)?;
    let short = number as f32;
    if number.is_finite() && short.is_infinite() {
        return Err(EncodeProblem::Expected(SHORT_FLOAT));
    }
    Ok(short)
}

fn signed(number: i64) -> WireContent {
    WireContent::Varint(number as u64)
}

fn zigzag(number: i64) -> WireContent {
    WireContent::Varint((number << 1 ^ number >> 63) as u64)
}
