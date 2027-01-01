use std::fmt;
use std::path::Path;

use crate::collection::ProtobufSource;
use crate::grpc::{frame, GrpcCall};
use crate::json_problem::JsonProblem;
use crate::json_tree::JsonNode;
use crate::protobuf::{EncodeError, ProtoSchema, SchemaError};
use crate::variables::placeholder_names;

const UNNAMED: &str = "body";
const FILE_EXTENSION: &str = "pb";
const CALL_EXTENSION: &str = "grpc";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtobufBodyError {
    NoSchema,
    NoMessage,
    NoMethod,
    UnknownMethod(String),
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
        let extension = match self.is_grpc() {
            true => CALL_EXTENSION,
            false => FILE_EXTENSION,
        };
        format!("{name}.{extension}")
    }

    pub(super) fn encode(&self, text: &str) -> Result<Vec<u8>, ProtobufBodyError> {
        let schema = self.schema()?;
        if self.message.is_empty() {
            return Err(ProtobufBodyError::NoMessage);
        }
        schema
            .encode(&self.message, written_json(text)?)
            .map_err(ProtobufBodyError::Encode)
    }

    pub(super) fn encode_call(&self, text: &str) -> Result<(Vec<u8>, GrpcCall), ProtobufBodyError> {
        let schema = self.schema()?;
        let path = self.chosen_method().ok_or(ProtobufBodyError::NoMethod)?;
        let method = schema
            .method(path)
            .cloned()
            .ok_or_else(|| ProtobufBodyError::UnknownMethod(path.to_string()))?;
        let messages = schema
            .encode_input(&method, written_json(text)?)
            .map_err(ProtobufBodyError::Encode)?;
        let data = messages.iter().flat_map(|message| frame(message)).collect();
        Ok((data, GrpcCall::new(schema, method)))
    }

    fn schema(&self) -> Result<ProtoSchema, ProtobufBodyError> {
        if self.schema_path.is_empty() {
            return Err(ProtobufBodyError::NoSchema);
        }
        ProtoSchema::load(Path::new(&self.schema_path)).map_err(ProtobufBodyError::Schema)
    }
}

fn written_json(text: &str) -> Result<JsonNode, ProtobufBodyError> {
    match text.trim() {
        "" => Ok(JsonNode::Object(Vec::new())),
        _ => JsonNode::parse(text).ok_or_else(|| ProtobufBodyError::of_invalid(text)),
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
            ProtobufBodyError::NoMethod => write!(formatter, "choose the gRPC method to call"),
            ProtobufBodyError::UnknownMethod(path) => {
                write!(formatter, "the .proto file has no gRPC method {path}")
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
