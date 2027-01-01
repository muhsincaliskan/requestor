use std::collections::HashSet;

use super::json_form;
use super::schema::{Cardinality, Field, FieldType, ProtoSchema};
use crate::json_tree::JsonNode;

const MAX_FIELDS: usize = 300;

struct Sampler<'s> {
    schema: &'s ProtoSchema,
    enclosing: Vec<usize>,
    fields: usize,
}

impl ProtoSchema {
    pub fn sample(&self, message: &str) -> Option<JsonNode> {
        let mut sampler = Sampler {
            schema: self,
            enclosing: Vec::new(),
            fields: 0,
        };
        sampler.message(self.message_index(message)?)
    }
}

impl Sampler<'_> {
    fn message(&mut self, index: usize) -> Option<JsonNode> {
        let message = self.schema.message(index);
        if json_form::is_special(&message.name) {
            let empty = self.schema.decode(&message.name, &[]).ok()?;
            return Some(empty.json);
        }
        if self.enclosing.contains(&index) {
            return None;
        }
        self.enclosing.push(index);
        let mut entries = Vec::new();
        let mut chosen = HashSet::new();
        for field in &message.fields {
            let is_alternative = field
                .one_of
                .as_ref()
                .is_some_and(|group| !chosen.insert(group));
            if is_alternative || self.fields >= MAX_FIELDS {
                continue;
            }
            self.fields += 1;
            if let Some(value) = self.field(field) {
                entries.push((field.json_name.clone(), value));
            }
        }
        self.enclosing.pop();
        Some(JsonNode::Object(entries))
    }

    fn field(&mut self, field: &Field) -> Option<JsonNode> {
        if field.cardinality == Cardinality::Map {
            return Some(JsonNode::Object(Vec::new()));
        }
        let value = match field.field_type {
            FieldType::Message(index) => self.message(index)?,
            other => self.schema.default_value(other),
        };
        Some(match field.cardinality {
            Cardinality::Repeated => JsonNode::Array(vec![value]),
            _ => value,
        })
    }
}
