mod builder;
mod scalar;
mod services;

use std::collections::HashMap;
use std::path::Path;

use super::error::SchemaError;
use super::method::ProtoMethod;
use super::source::SourceSet;
use builder::SchemaBuilder;

pub(super) use builder::lower_camel;
pub use scalar::Scalar;

#[derive(Debug, Default)]
pub struct ProtoSchema {
    messages: Vec<Message>,
    enums: Vec<Enumeration>,
    names: HashMap<String, FieldType>,
    offered: Vec<String>,
    methods: Vec<ProtoMethod>,
}

#[derive(Debug)]
pub(super) struct Message {
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Debug)]
pub(super) struct Field {
    pub name: String,
    pub json_name: String,
    pub number: u32,
    pub cardinality: Cardinality,
    pub field_type: FieldType,
    pub packed: bool,
    pub grouped: bool,
    pub one_of: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cardinality {
    Single,
    Repeated,
    Map,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldType {
    Scalar(Scalar),
    Enum(usize),
    Message(usize),
}

#[derive(Debug)]
pub(super) struct Enumeration {
    pub name: String,
    values: Vec<(String, i32)>,
}

impl ProtoSchema {
    pub fn load(path: &Path) -> Result<Self, SchemaError> {
        let sources = SourceSet::starting_at(path)?;
        let schema = SchemaBuilder::build(sources)?;
        if schema.offered.is_empty() && schema.methods.is_empty() {
            let file = path.file_name().unwrap_or(path.as_os_str());
            return Err(SchemaError::NoMessages {
                file: file.to_string_lossy().into_owned(),
            });
        }
        Ok(schema)
    }

    pub fn message_names(&self) -> &[String] {
        &self.offered
    }

    pub fn methods(&self) -> &[ProtoMethod] {
        &self.methods
    }

    pub(super) fn message(&self, index: usize) -> &Message {
        &self.messages[index]
    }

    pub(super) fn enumeration(&self, index: usize) -> &Enumeration {
        &self.enums[index]
    }

    pub(super) fn message_index(&self, name: &str) -> Option<usize> {
        match self.names.get(name) {
            Some(FieldType::Message(index)) => Some(*index),
            _ => None,
        }
    }
}

impl Message {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields
            .iter()
            .find(|field| field.json_name == name)
            .or_else(|| self.fields.iter().find(|field| field.name == name))
    }
}

impl Enumeration {
    pub fn number_of(&self, name: &str) -> Option<i32> {
        self.values
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, number)| *number)
    }

    pub fn name_of(&self, number: i32) -> Option<&str> {
        self.values
            .iter()
            .find(|(_, value)| *value == number)
            .map(|(name, _)| name.as_str())
    }

    pub fn default_number(&self) -> i32 {
        self.values.first().map_or(0, |(_, number)| *number)
    }
}
