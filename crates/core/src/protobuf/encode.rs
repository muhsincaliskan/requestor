use std::collections::{HashMap, HashSet};

use super::decode::{ANY, ANY_TYPE_KEY, ANY_TYPE_NUMBER, ANY_VALUE_KEY, ANY_VALUE_NUMBER};
use super::error::{EncodeError, EncodeProblem};
use super::json_form;
use super::json_input;
use super::schema::{Cardinality, Field, FieldType, Message, ProtoSchema};
use super::wire_writer::{WireContent, WireWriter};
use crate::json_tree::JsonNode;

const OBJECT: &str = "an object";
const LIST: &str = "a list";
const TYPE_ADDRESS: &str = "the address of a message type";

type Entries = Vec<(String, JsonNode)>;

impl ProtoSchema {
    pub fn encode(&self, message: &str, json: JsonNode) -> Result<Vec<u8>, EncodeError> {
        let index = self
            .message_index(message)
            .ok_or_else(|| EncodeProblem::UnknownMessage(message.to_string()))?;
        self.encoded_message(index, json)
    }

    fn encoded_message(&self, index: usize, json: JsonNode) -> Result<Vec<u8>, EncodeError> {
        let message = self.message(index);
        match json_input::plain(&message.name, json)? {
            JsonNode::Object(entries) if message.name == ANY => self.packed_message(index, entries),
            JsonNode::Object(entries) => self.encoded_fields(message, entries),
            _ => Err(EncodeProblem::Expected(OBJECT).into()),
        }
    }

    fn packed_message(&self, any: usize, mut entries: Entries) -> Result<Vec<u8>, EncodeError> {
        let Some(position) = entries.iter().position(|(key, _)| key == ANY_TYPE_KEY) else {
            return self.encoded_fields(self.message(any), entries);
        };
        let (_, address) = entries.remove(position);
        let JsonNode::String(address) = address else {
            return Err(
                EncodeError::from(EncodeProblem::Expected(TYPE_ADDRESS)).inside(ANY_TYPE_KEY)
            );
        };
        let name = address.rsplit('/').next().unwrap_or_default();
        let value = entries.iter().position(|(key, _)| key == ANY_VALUE_KEY);
        let holds_value =
            json_form::is_special(name) || (json_form::is_empty(name) && value.is_some());
        let content = if holds_value {
            let value = value.map(|position| entries.swap_remove(position));
            value.map_or(JsonNode::Null, |(_, value)| value)
        } else {
            JsonNode::Object(entries)
        };
        let content = self.encode(name, content)?;
        let mut writer = WireWriter::default();
        writer.record(
            ANY_TYPE_NUMBER,
            &WireContent::Delimited(address.into_bytes()),
        );
        writer.record(ANY_VALUE_NUMBER, &WireContent::Delimited(content));
        Ok(writer.into_bytes())
    }

    fn encoded_fields(&self, message: &Message, entries: Entries) -> Result<Vec<u8>, EncodeError> {
        let mut chosen = HashMap::new();
        let mut written = HashSet::new();
        let mut parts = Vec::with_capacity(entries.len());
        for (name, value) in entries {
            let field = message.field(&name).ok_or_else(|| {
                EncodeError::from(EncodeProblem::UnknownField(message.name.clone())).inside(&name)
            })?;
            if value == JsonNode::Null && !self.accepts_null(field) {
                continue;
            }
            if !written.insert(field.number) {
                return Err(EncodeError::from(EncodeProblem::Repeated).inside(&name));
            }
            let sibling = field
                .one_of
                .as_ref()
                .and_then(|group| chosen.insert(group, &field.json_name));
            if let Some(sibling) = sibling {
                let problem = EncodeProblem::SameOneOf(sibling.clone());
                return Err(EncodeError::from(problem).inside(&name));
            }
            let encoded = self
                .encoded_field(field, value)
                .map_err(|error| error.inside(&name))?;
            parts.push((field.number, encoded));
        }
        parts.sort_by_key(|(number, _)| *number);
        Ok(parts.into_iter().flat_map(|(_, bytes)| bytes).collect())
    }

    fn accepts_null(&self, field: &Field) -> bool {
        field.cardinality == Cardinality::Single
            && match field.field_type {
                FieldType::Message(index) => json_input::is_any_value(&self.message(index).name),
                FieldType::Enum(index) => self.enumeration(index).name == json_form::NULL_ENUM,
                FieldType::Scalar(_) => false,
            }
    }

    fn encoded_field(&self, field: &Field, value: JsonNode) -> Result<Vec<u8>, EncodeError> {
        let mut writer = WireWriter::default();
        match (field.cardinality, value) {
            (Cardinality::Single, value) => self.write(&mut writer, field, value)?,
            (Cardinality::Repeated, JsonNode::Array(items)) => {
                self.write_list(&mut writer, field, items)?;
            }
            (Cardinality::Repeated, _) => return Err(EncodeProblem::Expected(LIST).into()),
            (Cardinality::Map, JsonNode::Object(entries)) => {
                self.write_map(&mut writer, field, entries)?;
            }
            (Cardinality::Map, _) => return Err(EncodeProblem::Expected(OBJECT).into()),
        }
        Ok(writer.into_bytes())
    }

    fn write(
        &self,
        writer: &mut WireWriter,
        field: &Field,
        value: JsonNode,
    ) -> Result<(), EncodeError> {
        match field.field_type {
            FieldType::Message(index) if field.grouped => {
                writer.group(field.number, &self.encoded_message(index, value)?);
            }
            field_type => writer.record(field.number, &self.encoded_value(field_type, value)?),
        }
        Ok(())
    }

    fn write_list(
        &self,
        writer: &mut WireWriter,
        field: &Field,
        items: Vec<JsonNode>,
    ) -> Result<(), EncodeError> {
        let mut packed = WireWriter::default();
        let is_packed = field.packed && !items.is_empty();
        for (position, item) in items.into_iter().enumerate() {
            let written = if is_packed {
                self.encoded_value(field.field_type, item)
                    .map(|content| packed.content(&content))
            } else {
                self.write(writer, field, item)
            };
            written.map_err(|error| error.inside_item(position))?;
        }
        if is_packed {
            writer.record(field.number, &WireContent::Delimited(packed.into_bytes()));
        }
        Ok(())
    }

    fn write_map(
        &self,
        writer: &mut WireWriter,
        field: &Field,
        entries: Entries,
    ) -> Result<(), EncodeError> {
        let FieldType::Message(index) = field.field_type else {
            return Err(EncodeProblem::Expected(OBJECT).into());
        };
        for (key, value) in entries {
            let encoded = self
                .encoded_entry(self.message(index), &key, value)
                .map_err(|error| error.inside(&key))?;
            writer.record(field.number, &WireContent::Delimited(encoded));
        }
        Ok(())
    }

    fn encoded_entry(
        &self,
        entry: &Message,
        key: &str,
        value: JsonNode,
    ) -> Result<Vec<u8>, EncodeError> {
        let mut writer = WireWriter::default();
        for (field, node) in entry
            .fields
            .iter()
            .zip([json_input::map_key(key, &entry.fields), value])
        {
            self.write(&mut writer, field, node)?;
        }
        Ok(writer.into_bytes())
    }

    fn encoded_value(
        &self,
        field_type: FieldType,
        value: JsonNode,
    ) -> Result<WireContent, EncodeError> {
        match field_type {
            FieldType::Message(index) => self
                .encoded_message(index, value)
                .map(WireContent::Delimited),
            FieldType::Enum(index) => {
                json_input::enum_number(self.enumeration(index), &value).map_err(EncodeError::from)
            }
            FieldType::Scalar(scalar) => {
                json_input::scalar(scalar, value).map_err(EncodeError::from)
            }
        }
    }
}
