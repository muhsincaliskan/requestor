use std::fmt;
use std::path::Path;

use crate::collection::ProtobufSource;
use crate::json_problem::JsonProblem;
use crate::json_tree::JsonNode;
use crate::protobuf::{EncodeError, ProtoSchema, SchemaError};
use crate::variables::placeholder_names;

const UNNAMED: &str = "body";
const FILE_EXTENSION: &str = "pb";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtobufBodyError {
    NoSchema,
    NoMessage,
    Schema(SchemaError),
    Undefined(Vec<String>),
    InvalidJson(Option<JsonProblem>),
    Encode(EncodeError),
}

impl ProtobufSource {
    pub(super) fn file_name(&self) -> String {
        let name = match self.message.rsplit('.').next() {
            Some(name) if !name.is_empty() => name,
            _ => UNNAMED,
        };
        format!("{name}.{FILE_EXTENSION}")
    }

    pub(super) fn encode(&self, text: &str) -> Result<Vec<u8>, ProtobufBodyError> {
        if self.schema_path.is_empty() {
            return Err(ProtobufBodyError::NoSchema);
        }
        if self.message.is_empty() {
            return Err(ProtobufBodyError::NoMessage);
        }
        let schema =
            ProtoSchema::load(Path::new(&self.schema_path)).map_err(ProtobufBodyError::Schema)?;
        let json = match text.trim() {
            "" => JsonNode::Object(Vec::new()),
            _ => JsonNode::parse(text).ok_or_else(|| ProtobufBodyError::of_invalid(text))?,
        };
        schema
            .encode(&self.message, json)
            .map_err(ProtobufBodyError::Encode)
    }
}

impl ProtobufBodyError {
    fn of_invalid(text: &str) -> Self {
        let undefined = placeholder_names(text);
        match undefined.is_empty() {
            true => ProtobufBodyError::InvalidJson(JsonProblem::find(text)),
            false => ProtobufBodyError::Undefined(undefined),
        }
    }
}

impl fmt::Display for ProtobufBodyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtobufBodyError::NoSchema => {
                write!(formatter, "choose the .proto file of the protobuf body")
            }
            ProtobufBodyError::NoMessage => {
                write!(formatter, "choose the message type of the protobuf body")
            }
            ProtobufBodyError::Schema(error) => write!(formatter, "protobuf schema: {error}"),
            ProtobufBodyError::Undefined(names) => write!(
                formatter,
                "protobuf body: no value for {}",
                names.join(", ")
            ),
            ProtobufBodyError::InvalidJson(Some(problem)) => write!(
                formatter,
                "protobuf body, line {}, column {}: {}",
                problem.line, problem.column, problem.reason
            ),
            ProtobufBodyError::InvalidJson(None) => {
                write!(formatter, "protobuf body: the text is not valid JSON")
            }
            ProtobufBodyError::Encode(error) => write!(formatter, "protobuf body: {error}"),
        }
    }
}

impl std::error::Error for ProtobufBodyError {}
