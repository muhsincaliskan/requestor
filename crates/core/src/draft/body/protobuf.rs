use std::path::Path;

use super::{BodyDraft, BodyKind};
use crate::collection::ProtobufSource;
use crate::json_tree::JsonNode;
use crate::protobuf::{EncodeError, ProtoMethod, ProtoSchema};
use crate::variables::placeholder_names;

impl BodyDraft {
    pub fn adopt_proto_schema(&mut self, schema: &ProtoSchema) {
        match self.kind {
            BodyKind::Grpc => self.adopt_proto_methods(schema),
            _ => self.adopt_proto_messages(schema),
        }
    }

    fn adopt_proto_messages(&mut self, schema: &ProtoSchema) {
        let names = schema.message_names();
        if names.contains(&self.protobuf.message) {
            return;
        }
        match names {
            [only] => self.choose_proto_message(schema, only),
            _ => self.protobuf.message.clear(),
        }
    }

    fn adopt_proto_methods(&mut self, schema: &ProtoSchema) {
        let known = self.chosen_proto_method(schema);
        match (known, schema.methods()) {
            (Some(method), _) | (None, [method]) => self.choose_proto_method(schema, method),
            _ => {
                self.protobuf.message.clear();
                self.protobuf.method = Some(String::new());
            }
        }
    }

    pub fn chosen_proto_method<'s>(&self, schema: &'s ProtoSchema) -> Option<&'s ProtoMethod> {
        let chosen = self.protobuf.chosen_method()?;
        (self.kind == BodyKind::Grpc)
            .then(|| schema.method(chosen))
            .flatten()
    }

    pub fn choose_proto_message(&mut self, schema: &ProtoSchema, message: &str) {
        let method = self.protobuf.method.clone();
        self.choose_proto(schema, message, method);
    }

    pub fn choose_proto_method(&mut self, schema: &ProtoSchema, method: &ProtoMethod) {
        self.choose_proto(schema, &method.input, Some(method.path.clone()));
    }

    fn choose_proto(&mut self, schema: &ProtoSchema, message: &str, method: Option<String>) {
        let is_untouched = self.raw.trim().is_empty()
            || self.inserted_sample.as_ref() == Some(&self.raw)
            || self.proto_sample(schema).as_ref() == Some(&self.raw);
        self.protobuf.message = message.to_string();
        self.protobuf.method = method;
        if is_untouched {
            self.insert_proto_sample(schema);
        }
    }

    pub fn insert_proto_sample(&mut self, schema: &ProtoSchema) -> bool {
        let Some(sample) = self.proto_sample(schema) else {
            return false;
        };
        self.inserted_sample = Some(sample.clone());
        self.raw = sample;
        true
    }

    fn proto_sample(&self, schema: &ProtoSchema) -> Option<String> {
        let sample = match self.chosen_proto_method(schema) {
            Some(method) => schema.sample_input(method),
            None => schema.sample(&self.protobuf.message),
        };
        sample.map(|sample| sample.to_text(true))
    }

    pub fn is_proto_target_chosen(&self, schema: &ProtoSchema) -> bool {
        match self.kind {
            BodyKind::Grpc => self.chosen_proto_method(schema).is_some(),
            _ => !self.protobuf.message.is_empty(),
        }
    }

    pub fn proto_mismatch(&self, schema: &ProtoSchema) -> Option<EncodeError> {
        if !self.is_proto_target_chosen(schema) || self.has_placeholders() {
            return None;
        }
        let json = JsonNode::parse(&self.raw)?;
        match self.chosen_proto_method(schema) {
            Some(method) => schema.encode_input(method, json).err(),
            None => schema.encode(&self.protobuf.message, json).err(),
        }
    }

    pub fn proto_file(&self) -> Option<&Path> {
        let path = self.protobuf.schema_path.as_str();
        (self.kind == BodyKind::Protobuf && !path.is_empty()).then(|| Path::new(path))
    }

    pub fn has_placeholders(&self) -> bool {
        !placeholder_names(&self.raw).is_empty()
    }

    pub(super) fn stored_protobuf(&self) -> Option<ProtobufSource> {
        let is_kept = match self.kind {
            BodyKind::Protobuf | BodyKind::Grpc => true,
            BodyKind::Raw | BodyKind::Soap => false,
            _ => self.protobuf != ProtobufSource::default(),
        };
        let mut stored = is_kept.then(|| self.protobuf.clone())?;
        if self.kind == BodyKind::Protobuf {
            stored.method = None;
        }
        Some(stored)
    }
}

#[cfg(test)]
mod tests;
