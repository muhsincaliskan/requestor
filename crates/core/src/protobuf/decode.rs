use std::collections::HashMap;

use super::error::DecodeError;
use super::json_form;
use super::records::{merged, Records, MAX_VALUES};
use super::schema::{Cardinality, Field, FieldType, ProtoSchema};
use super::wire::{WireReader, WireValue};
use crate::json_tree::JsonNode;

const MAX_DEPTH: usize = 100;
pub(super) const ANY: &str = "google.protobuf.Any";
pub(super) const ANY_TYPE_KEY: &str = "@type";
pub(super) const ANY_VALUE_KEY: &str = "value";
pub(super) const ANY_TYPE_NUMBER: u32 = 1;
pub(super) const ANY_VALUE_NUMBER: u32 = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    pub json: JsonNode,
    pub unknown_fields: usize,
}

struct Decoder<'s> {
    schema: &'s ProtoSchema,
    unknown_fields: usize,
    depth: usize,
    values: usize,
}

impl ProtoSchema {
    pub(super) fn default_value(&self, field_type: FieldType) -> JsonNode {
        match field_type {
            FieldType::Scalar(scalar) => json_form::default_scalar(scalar),
            FieldType::Enum(index) => {
                let enumeration = self.enumeration(index);
                json_form::enum_value(enumeration, enumeration.default_number())
            }
            FieldType::Message(_) => JsonNode::Null,
        }
    }

    pub fn decode(&self, message: &str, body: &[u8]) -> Result<Decoded, DecodeError> {
        let index = self
            .message_index(message)
            .ok_or_else(|| DecodeError::UnknownMessage(message.to_string()))?;
        let mut decoder = Decoder {
            schema: self,
            unknown_fields: 0,
            depth: 0,
            values: 0,
        };
        let json = decoder.message(index, body)?;
        Ok(Decoded {
            json,
            unknown_fields: decoder.unknown_fields,
        })
    }
}

impl Decoder<'_> {
    fn message(&mut self, index: usize, bytes: &[u8]) -> Result<JsonNode, DecodeError> {
        if self.depth >= MAX_DEPTH {
            return Err(DecodeError::TooDeep {
                field: self.schema.message(index).name.clone(),
            });
        }
        self.depth += 1;
        let decoded = self.message_content(index, bytes);
        self.depth -= 1;
        decoded
    }

    fn message_content(&mut self, index: usize, bytes: &[u8]) -> Result<JsonNode, DecodeError> {
        let schema = self.schema;
        let message = schema.message(index);
        let mut records = Records::read(bytes)?;
        if message.name == ANY {
            if let Some(packed) = self.packed_message(&records)? {
                return Ok(packed);
            }
        }
        let mut entries = Vec::new();
        for field in &message.fields {
            if let Some(values) = records.take(field.number) {
                let value = self
                    .field(field, &values)
                    .map_err(|error| error.inside(&field.name))?;
                entries.push((field.json_name.clone(), value));
            }
        }
        self.unknown_fields += records.len();
        let absent = || match message.fields.first() {
            Some(field) => schema.default_value(field.field_type),
            None => JsonNode::Null,
        };
        Ok(json_form::canonical(&message.name, entries, absent))
    }

    fn packed_message(&mut self, records: &Records) -> Result<Option<JsonNode>, DecodeError> {
        let Some(WireValue::Delimited(address)) = records.last(ANY_TYPE_NUMBER) else {
            return Ok(None);
        };
        let address = String::from_utf8_lossy(address);
        let name = address.rsplit('/').next().unwrap_or_default();
        let Some(index) = self.schema.message_index(name) else {
            return Ok(None);
        };
        let content = match records.last(ANY_VALUE_NUMBER) {
            Some(WireValue::Delimited(content)) => content,
            _ => &[],
        };
        let mut entries = vec![(
            ANY_TYPE_KEY.to_string(),
            JsonNode::String(address.to_string()),
        )];
        match self.message(index, content)? {
            JsonNode::Object(fields) if !json_form::is_special(name) => entries.extend(fields),
            other => entries.push((ANY_VALUE_KEY.to_string(), other)),
        }
        Ok(Some(JsonNode::Object(entries)))
    }

    fn field(&mut self, field: &Field, values: &[WireValue]) -> Result<JsonNode, DecodeError> {
        match field.cardinality {
            Cardinality::Single => self.single(field.field_type, values),
            Cardinality::Repeated => self.repeated(field.field_type, values),
            Cardinality::Map => self.map(field.field_type, values),
        }
    }

    fn single(
        &mut self,
        field_type: FieldType,
        values: &[WireValue],
    ) -> Result<JsonNode, DecodeError> {
        let FieldType::Message(index) = field_type else {
            return match values.last() {
                Some(value) => self.value(field_type, *value),
                None => Ok(self.schema.default_value(field_type)),
            };
        };
        match values {
            [value] => self.value(field_type, *value),
            parts => self.message(index, &merged(parts)?),
        }
    }

    fn repeated(
        &mut self,
        field_type: FieldType,
        values: &[WireValue],
    ) -> Result<JsonNode, DecodeError> {
        let mut items = Vec::with_capacity(values.len());
        for value in values {
            match value {
                WireValue::Delimited(packed) if field_type.can_be_packed() => {
                    let mut reader = WireReader::new(packed);
                    while !reader.is_finished() {
                        let element = json_form::packed_element(field_type, &mut reader)?;
                        items.push(self.value(field_type, element)?);
                    }
                }
                single => items.push(self.value(field_type, *single)?),
            }
        }
        Ok(JsonNode::Array(items))
    }

    fn map(&mut self, entry: FieldType, values: &[WireValue]) -> Result<JsonNode, DecodeError> {
        let mut positions: HashMap<String, usize> = HashMap::new();
        let mut entries: Vec<(String, JsonNode)> = Vec::with_capacity(values.len());
        for value in values {
            let (key, value) = self.map_entry(entry, *value)?;
            match positions.get(&key) {
                Some(position) => entries[*position].1 = value,
                None => {
                    positions.insert(key.clone(), entries.len());
                    entries.push((key, value));
                }
            }
        }
        Ok(JsonNode::Object(entries))
    }

    fn map_entry(
        &mut self,
        entry: FieldType,
        value: WireValue,
    ) -> Result<(String, JsonNode), DecodeError> {
        let (FieldType::Message(index), WireValue::Delimited(bytes)) = (entry, value) else {
            return Err(DecodeError::mismatch());
        };
        let records = Records::read(bytes)?;
        let mut parts = self
            .schema
            .message(index)
            .fields
            .iter()
            .map(|field| self.single(field.field_type, records.of(field.number)));
        let key = parts.next().unwrap_or(Ok(JsonNode::Null))?;
        let value = parts.next().unwrap_or(Ok(JsonNode::Null))?;
        Ok((json_form::map_key(key), value))
    }

    fn value(&mut self, field_type: FieldType, value: WireValue) -> Result<JsonNode, DecodeError> {
        self.values += 1;
        if self.values > MAX_VALUES {
            return Err(DecodeError::TooManyValues);
        }
        match (field_type, value) {
            (FieldType::Message(index), WireValue::Delimited(bytes) | WireValue::Group(bytes)) => {
                self.message(index, bytes)
            }
            (FieldType::Enum(index), WireValue::Varint(number)) => Ok(json_form::enum_value(
                self.schema.enumeration(index),
                number as i32,
            )),
            (FieldType::Scalar(scalar), value) => json_form::scalar(scalar, value),
            _ => Err(DecodeError::mismatch()),
        }
    }
}
