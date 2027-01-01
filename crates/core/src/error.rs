use std::fmt;

use crate::prepared::ProtobufBodyError;

#[derive(Debug)]
pub enum CoreError {
    InvalidJson(serde_json::Error),
    MissingUrl,
    InvalidFormField(String),
    UnreadableFile { path: String, reason: String },
    Protobuf(ProtobufBodyError),
}

impl fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::InvalidJson(source) => write!(formatter, "invalid JSON: {source}"),
            CoreError::MissingUrl => write!(formatter, "the request has no URL"),
            CoreError::InvalidFormField(name) => {
                write!(formatter, "form field {name:?} contains a line break")
            }
            CoreError::Protobuf(error) => error.fmt(formatter),
            CoreError::UnreadableFile { path, reason } => {
                write!(formatter, "cannot read {path}: {reason}")
            }
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CoreError::InvalidJson(source) => Some(source),
            CoreError::Protobuf(error) => Some(error),
            CoreError::MissingUrl
            | CoreError::InvalidFormField(_)
            | CoreError::UnreadableFile { .. } => None,
        }
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(source: serde_json::Error) -> Self {
        CoreError::InvalidJson(source)
    }
}

impl From<ProtobufBodyError> for CoreError {
    fn from(source: ProtobufBodyError) -> Self {
        CoreError::Protobuf(source)
    }
}
