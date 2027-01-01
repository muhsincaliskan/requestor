use std::collections::HashSet;

use super::{Cardinality, Enumeration, Field, FieldType, Message, ProtoSchema, Scalar};
use crate::protobuf::error::SchemaError;
use crate::protobuf::source::SourceSet;
use crate::protobuf::syntax::{
    EnumDeclaration, FieldDeclaration, FileDeclaration, MessageDeclaration, TypeDeclaration,
};

pub(super) const SEPARATOR: char = '.';
const MAP_KEY: &str = "key";
const MAP_VALUE: &str = "value";
const MAP_KEY_NUMBER: u32 = 1;
const MAP_VALUE_NUMBER: u32 = 2;

#[derive(Default)]
pub struct SchemaBuilder {
    pub(super) schema: ProtoSchema,
    declared: Vec<Vec<FieldDeclaration>>,
    missing_imports: Vec<String>,
}

impl SchemaBuilder {
    pub fn build(sources: SourceSet) -> Result<ProtoSchema, SchemaError> {
        let mut builder = SchemaBuilder {
            missing_imports: sources.missing_imports,
            ..SchemaBuilder::default()
        };
        let mut services = Vec::new();
        for mut file in sources.files {
            let declared = std::mem::take(&mut file.services);
            services.push((file.package.clone(), declared));
            builder.declare_file(file)?;
        }
        let offered = builder.schema.messages.iter();
        builder.schema.offered = offered.map(|message| message.name.clone()).collect();
        builder.declare_missing(sources.well_known)?;
        for (index, fields) in std::mem::take(&mut builder.declared)
            .into_iter()
            .enumerate()
        {
            builder.link(index, fields)?;
        }
        for (package, declared) in services {
            builder.link_services(&package, declared);
        }
        Ok(builder.schema)
    }

    fn declare_file(&mut self, file: FileDeclaration) -> Result<(), SchemaError> {
        self.declare_enums(file.enums, &file.package)?;
        self.declare_messages(file.messages, &file.package)
    }

    fn declare_missing(&mut self, mut file: FileDeclaration) -> Result<(), SchemaError> {
        let is_missing = |name: &str| {
            let name = qualified(&file.package, name);
            !self.schema.names.contains_key(&name)
        };
        file.messages.retain(|message| is_missing(&message.name));
        file.enums
            .retain(|declaration| is_missing(&declaration.name));
        self.declare_file(file)
    }

    fn declare_messages(
        &mut self,
        messages: Vec<MessageDeclaration>,
        scope: &str,
    ) -> Result<(), SchemaError> {
        for message in messages {
            let name = qualified(scope, &message.name);
            let index = self.schema.messages.len();
            self.register(&name, FieldType::Message(index))?;
            self.schema.messages.push(Message {
                name: name.clone(),
                fields: Vec::new(),
            });
            self.declared.push(message.fields);
            self.declare_enums(message.enums, &name)?;
            self.declare_messages(message.messages, &name)?;
        }
        Ok(())
    }

    fn declare_enums(
        &mut self,
        enums: Vec<EnumDeclaration>,
        scope: &str,
    ) -> Result<(), SchemaError> {
        for declaration in enums {
            let index = self.schema.enums.len();
            let name = qualified(scope, &declaration.name);
            self.register(&name, FieldType::Enum(index))?;
            self.schema.enums.push(Enumeration {
                name,
                values: declaration.values,
            });
        }
        Ok(())
    }

    fn register(&mut self, name: &str, defined: FieldType) -> Result<(), SchemaError> {
        match self.schema.names.insert(name.to_string(), defined) {
            Some(_) => Err(SchemaError::RepeatedName(name.to_string())),
            None => Ok(()),
        }
    }

    fn link(&mut self, index: usize, fields: Vec<FieldDeclaration>) -> Result<(), SchemaError> {
        let message = self.schema.messages[index].name.clone();
        let mut numbers = HashSet::new();
        for declaration in fields {
            let number = declaration.number;
            if !numbers.insert(number) {
                return Err(SchemaError::RepeatedNumber { message, number });
            }
            let field = self.linked(declaration, &message)?;
            self.schema.messages[index].fields.push(field);
        }
        Ok(())
    }

    fn linked(
        &mut self,
        declaration: FieldDeclaration,
        message: &str,
    ) -> Result<Field, SchemaError> {
        let path = qualified(message, &declaration.name);
        let (field_type, cardinality) = match &declaration.field_type {
            TypeDeclaration::Named(name) | TypeDeclaration::Group(name) => (
                self.resolve(name, message, &path)?,
                match declaration.repeated {
                    true => Cardinality::Repeated,
                    false => Cardinality::Single,
                },
            ),
            TypeDeclaration::Map { key, value } => {
                let key = self.resolve(key, message, &path)?;
                let value = self.resolve(value, message, &path)?;
                (self.map_entry(path, key, value), Cardinality::Map)
            }
        };
        Ok(Field {
            json_name: declaration
                .json_name
                .unwrap_or_else(|| lower_camel(&declaration.name)),
            name: declaration.name,
            number: declaration.number,
            cardinality,
            field_type,
            packed: declaration.packed.unwrap_or_default() && field_type.can_be_packed(),
            grouped: matches!(declaration.field_type, TypeDeclaration::Group(_)),
            one_of: declaration.one_of,
        })
    }

    fn map_entry(&mut self, name: String, key: FieldType, value: FieldType) -> FieldType {
        self.schema.messages.push(Message {
            name,
            fields: vec![
                Field::entry(MAP_KEY, MAP_KEY_NUMBER, key),
                Field::entry(MAP_VALUE, MAP_VALUE_NUMBER, value),
            ],
        });
        FieldType::Message(self.schema.messages.len() - 1)
    }

    fn resolve(&self, name: &str, scope: &str, field: &str) -> Result<FieldType, SchemaError> {
        if let Some(scalar) = Scalar::named(name) {
            return Ok(FieldType::Scalar(scalar));
        }
        self.find(name, scope)
            .ok_or_else(|| SchemaError::UnknownType {
                field: field.to_string(),
                type_name: name.trim_start_matches(SEPARATOR).to_string(),
                missing_imports: self.missing_imports.clone(),
            })
    }

    pub(super) fn find(&self, name: &str, scope: &str) -> Option<FieldType> {
        let found = match name.strip_prefix(SEPARATOR) {
            Some(absolute) => self.schema.names.get(absolute),
            None => {
                enclosing(scope).find_map(|outer| self.schema.names.get(&qualified(outer, name)))
            }
        };
        found.copied()
    }
}

impl Field {
    fn entry(name: &str, number: u32, field_type: FieldType) -> Self {
        Field {
            name: name.to_string(),
            json_name: name.to_string(),
            number,
            cardinality: Cardinality::Single,
            field_type,
            packed: false,
            grouped: false,
            one_of: None,
        }
    }
}

fn enclosing(scope: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(scope), |inner| {
        (!inner.is_empty()).then(|| inner.rsplit_once(SEPARATOR).map_or("", |(outer, _)| outer))
    })
}

pub(super) fn qualified(scope: &str, name: &str) -> String {
    match scope {
        "" => name.to_string(),
        _ => format!("{scope}{SEPARATOR}{name}"),
    }
}

pub fn lower_camel(name: &str) -> String {
    let mut raised = false;
    let mut camel = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '_' => raised = true,
            other if raised => {
                camel.push(other.to_ascii_uppercase());
                raised = false;
            }
            other => camel.push(other),
        }
    }
    camel
}
