use std::path::Path;

use requestor_core::protobuf::{Decoded, ProtoSchema};
use requestor_core::response::ResponseFormat;

use super::ResponseView;

const SCHEMA_FAILURE: &str = "Could not read the schema:";
const DECODE_FAILURE: &str = "Could not decode the body as";
const CUT_OFF: &str = "The response was cut off at the size limit.";

#[derive(Default)]
pub struct ProtobufSelection {
    file_name: String,
    schema: Option<Result<ProtoSchema, String>>,
    message: Option<String>,
    follows_request: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProtobufStage<'a> {
    NeedsSchema,
    NeedsMessage,
    Failed(&'a str),
    Decoded { unknown_fields: usize },
}

struct DecodedBody {
    json: Vec<u8>,
    unknown_fields: usize,
}

#[derive(Default)]
pub(super) struct ProtobufBody {
    pub selection: ProtobufSelection,
    outcome: Option<Result<DecodedBody, String>>,
}

impl ProtobufSelection {
    pub fn file_name(&self) -> Option<&str> {
        self.schema.as_ref().map(|_| self.file_name.as_str())
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn message_names(&self) -> &[String] {
        self.usable_schema().map_or(&[], ProtoSchema::message_names)
    }

    fn usable_schema(&self) -> Option<&ProtoSchema> {
        self.schema.as_ref()?.as_ref().ok()
    }

    pub(super) fn json_of(&self, body: &[u8]) -> Option<String> {
        let message = self.message.as_deref()?;
        let decoded = self.usable_schema()?.decode(message, body).ok()?;
        Some(decoded.json.to_text(true))
    }

    fn use_file(&mut self, path: &Path) {
        self.file_name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        self.schema =
            Some(ProtoSchema::load(path).map_err(|error| format!("{SCHEMA_FAILURE} {error}")));
        self.keep_offered_message();
    }

    fn keep_offered_message(&mut self) {
        let Some(schema) = self.usable_schema() else {
            return;
        };
        let names = schema.message_names();
        let kept = self.message.as_ref().filter(|name| names.contains(name));
        self.message = match (kept, names) {
            (Some(kept), _) => Some(kept.clone()),
            (None, [only]) => Some(only.clone()),
            _ => None,
        };
    }

    fn decode(&self, body: &[u8], truncated: bool) -> Option<Result<DecodedBody, String>> {
        let schema = match self.schema.as_ref()? {
            Ok(schema) => schema,
            Err(reason) => return Some(Err(reason.clone())),
        };
        let message = self.message.as_deref()?;
        let decoded = schema.decode(message, body);
        Some(decoded.map(DecodedBody::from).map_err(|error| {
            let reason = format!("{DECODE_FAILURE} {message}: {error}");
            match truncated {
                true => format!("{reason}. {CUT_OFF}"),
                false => reason,
            }
        }))
    }
}

impl From<Decoded> for DecodedBody {
    fn from(decoded: Decoded) -> Self {
        DecodedBody {
            json: decoded.json.to_text(true).into_bytes(),
            unknown_fields: decoded.unknown_fields,
        }
    }
}

impl ProtobufBody {
    pub fn decoded(&self) -> Option<&[u8]> {
        match &self.outcome {
            Some(Ok(decoded)) => Some(&decoded.json),
            _ => None,
        }
    }

    pub fn forget_decoded(&mut self) {
        self.outcome = None;
    }
}

impl ResponseView {
    pub fn is_protobuf(&self) -> bool {
        self.is_protobuf
    }

    pub fn protobuf_selection(&self) -> &ProtobufSelection {
        &self.protobuf.selection
    }

    pub fn protobuf_stage(&self) -> ProtobufStage<'_> {
        match &self.protobuf.outcome {
            Some(Ok(decoded)) => ProtobufStage::Decoded {
                unknown_fields: decoded.unknown_fields,
            },
            Some(Err(reason)) => ProtobufStage::Failed(reason),
            None if self.protobuf.selection.schema.is_some() => ProtobufStage::NeedsMessage,
            None => ProtobufStage::NeedsSchema,
        }
    }

    pub fn use_proto_file(&mut self, path: &Path) {
        self.protobuf.selection.use_file(path);
        self.protobuf.selection.follows_request = false;
        self.decode_protobuf();
    }

    pub fn with_request_proto_file(mut self, path: Option<&Path>) -> Self {
        let selection = &self.protobuf.selection;
        let is_open = selection.schema.is_none() || selection.follows_request;
        if let Some(path) = path.filter(|_| self.is_protobuf && is_open) {
            self.use_proto_file(path);
            self.protobuf.selection.follows_request = true;
        }
        self
    }

    pub fn choose_message(&mut self, name: &str) {
        self.protobuf.selection.message = Some(name.to_string());
        self.decode_protobuf();
    }

    pub(super) fn decode_protobuf(&mut self) {
        if !self.is_protobuf {
            return;
        }
        self.protobuf.outcome = self.protobuf.selection.decode(&self.body, self.truncated);
        self.format = match self.protobuf.decoded() {
            Some(_) => ResponseFormat::Json,
            None => ResponseFormat::Binary,
        };
        self.changes = None;
        self.release_display();
    }
}

#[cfg(test)]
mod tests;
