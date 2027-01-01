use std::fmt;
use std::sync::Arc;

use crate::protobuf::{DecodeError, ProtoMethod, ProtoSchema};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrpcReplyError {
    Compressed,
    Unreadable(DecodeError),
}

#[derive(Debug, Clone)]
pub struct GrpcCall {
    schema: Arc<ProtoSchema>,
    method: ProtoMethod,
}

impl PartialEq for GrpcCall {
    fn eq(&self, other: &Self) -> bool {
        self.method == other.method && Arc::ptr_eq(&self.schema, &other.schema)
    }
}

impl GrpcCall {
    pub fn new(schema: ProtoSchema, method: ProtoMethod) -> Self {
        GrpcCall {
            schema: Arc::new(schema),
            method,
        }
    }

    pub fn streams_replies(&self) -> bool {
        self.method.server_streaming
    }

    pub(super) fn read_message(&self, message: &[u8]) -> Result<String, GrpcReplyError> {
        self.schema
            .decode(&self.method.output, message)
            .map(|decoded| decoded.json.to_text(false))
            .map_err(GrpcReplyError::Unreadable)
    }
}

impl fmt::Display for GrpcReplyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GrpcReplyError::Compressed => write!(
                formatter,
                "the server compressed its gRPC reply, which is not supported"
            ),
            GrpcReplyError::Unreadable(error) => {
                write!(formatter, "the gRPC reply does not fit the schema: {error}")
            }
        }
    }
}

impl std::error::Error for GrpcReplyError {}
