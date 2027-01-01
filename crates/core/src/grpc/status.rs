use std::fmt;

use crate::encoding::percent_decode;
use crate::header::{find_header, Header, CONTENT_TYPE};
use crate::media_type;
use crate::response::HttpResponse;

const STATUS_HEADER: &str = "grpc-status";
const MESSAGE_HEADER: &str = "grpc-message";
const OK: u32 = 0;
const UNKNOWN: u32 = 2;
const CANCELLED: u32 = 1;
const DEADLINE_EXCEEDED: u32 = 4;
const TIMEOUT_TEXT: &str = "The request timeout ended the stream; these messages came before it";
const CANCELLED_TEXT: &str = "You stopped the stream; these messages came before it";
const PLUS: &str = "+";
const ENCODED_PLUS: &str = "%2B";
const NO_STATUS_TEXT: &str = "The server ended the call without a gRPC status";
const UNNAMED: &str = "UNKNOWN_CODE";
const NAMES: [&str; 17] = [
    "OK",
    "CANCELLED",
    "UNKNOWN",
    "INVALID_ARGUMENT",
    "DEADLINE_EXCEEDED",
    "NOT_FOUND",
    "ALREADY_EXISTS",
    "PERMISSION_DENIED",
    "RESOURCE_EXHAUSTED",
    "FAILED_PRECONDITION",
    "ABORTED",
    "OUT_OF_RANGE",
    "UNIMPLEMENTED",
    "INTERNAL",
    "UNAVAILABLE",
    "DATA_LOSS",
    "UNAUTHENTICATED",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcStatus {
    pub code: u32,
    pub message: String,
}

impl GrpcStatus {
    fn from_headers(headers: &[Header]) -> Self {
        let Some(status) = find_header(headers, STATUS_HEADER) else {
            return GrpcStatus {
                code: UNKNOWN,
                message: NO_STATUS_TEXT.to_string(),
            };
        };
        let message = find_header(headers, MESSAGE_HEADER);
        GrpcStatus {
            code: status.value.trim().parse().unwrap_or(UNKNOWN),
            message: message.map_or_else(String::new, |header| readable_text(&header.value)),
        }
    }

    pub fn is_ok(&self) -> bool {
        self.code == OK
    }

    pub fn summary(&self) -> String {
        match self.message.as_str() {
            "" => self.to_string(),
            message => format!("{self}: {message}"),
        }
    }

    pub fn name(&self) -> &'static str {
        usize::try_from(self.code)
            .ok()
            .and_then(|code| NAMES.get(code).copied())
            .unwrap_or(UNNAMED)
    }
}

fn readable_text(message: &str) -> String {
    percent_decode(&message.replace(PLUS, ENCODED_PLUS))
}

impl fmt::Display for GrpcStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.code, self.name())
    }
}

impl HttpResponse {
    pub fn is_grpc(&self) -> bool {
        self.header(CONTENT_TYPE).is_some_and(media_type::is_grpc)
    }

    pub fn grpc_status(&self) -> Option<GrpcStatus> {
        let cut_before_status = self.truncated && self.header(STATUS_HEADER).is_none();
        (self.is_grpc() && !cut_before_status).then(|| GrpcStatus::from_headers(&self.headers))
    }

    pub fn grpc_failure(&self) -> Option<GrpcStatus> {
        self.grpc_status().filter(|status| !status.is_ok())
    }

    pub fn stop_by_hand(&mut self) {
        if self.is_grpc() {
            self.stop(CANCELLED, CANCELLED_TEXT);
        }
    }

    pub(crate) fn stop_at_deadline(&mut self) {
        self.stop(DEADLINE_EXCEEDED, TIMEOUT_TEXT);
    }

    fn stop(&mut self, code: u32, message: &str) {
        self.headers
            .push(Header::new(STATUS_HEADER, code.to_string()));
        self.headers.push(Header::new(MESSAGE_HEADER, message));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::GrpcStatus;
    use crate::header::Header;
    use crate::response::HttpResponse;

    fn status(headers: &[(&str, &str)]) -> Option<GrpcStatus> {
        let headers: Vec<Header> = headers
            .iter()
            .map(|(name, value)| Header::new(*name, *value))
            .collect();
        HttpResponse {
            status: 200,
            reason: String::new(),
            version: String::new(),
            headers,
            body: Vec::new(),
            truncated: false,
            elapsed: Duration::ZERO,
            timing: None,
        }
        .grpc_status()
    }

    #[test]
    fn code_and_message_come_from_the_headers() {
        let found = status(&[
            ("content-type", "application/grpc+proto"),
            ("grpc-status", "5"),
            ("grpc-message", "m%C3%BC%C5%9Fteri+1 yok"),
        ])
        .unwrap();
        assert_eq!(found.to_string(), "5 NOT_FOUND");
        assert_eq!(found.message, "müşteri+1 yok");
        assert!(!found.is_ok());
    }

    #[test]
    fn a_reply_without_a_status_is_not_a_success() {
        let found = status(&[("content-type", "application/grpc")]).unwrap();
        assert_eq!(found.to_string(), "2 UNKNOWN");
        assert!(!found.message.is_empty());
    }

    #[test]
    fn codes_outside_the_standard_are_kept() {
        let found = status(&[("content-type", "application/grpc"), ("grpc-status", "99")]);
        assert_eq!(found.unwrap().to_string(), "99 UNKNOWN_CODE");
    }

    #[test]
    fn other_responses_have_no_grpc_status() {
        assert_eq!(status(&[("grpc-status", "0")]), None);
        for kind in ["text/html", "application/grpc-web", "application/json"] {
            assert_eq!(
                status(&[("content-type", kind), ("grpc-status", "0")]),
                None
            );
        }
    }
}
