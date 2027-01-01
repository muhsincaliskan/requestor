use std::fmt;

use requestor_core::header::{find_header, CONTENT_TYPE};
use requestor_core::prepared::{BodySource, PreparedRequest};
use requestor_core::response::ResponseFormat;

use super::ResponseView;
use crate::file_name::safe_stem;

const UNNAMED_STEM: &str = "response";

pub struct ResponseFile {
    pub name: String,
    pub contents: Vec<u8>,
    pub truncated: bool,
}

impl fmt::Debug for ResponseFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResponseFile")
            .field("name", &self.name)
            .field("bytes", &self.contents.len())
            .field("truncated", &self.truncated)
            .finish()
    }
}

impl ResponseFile {
    pub fn encoded_body(request: PreparedRequest) -> Option<Self> {
        let BodySource::Protobuf(name) = request.body_source else {
            return None;
        };
        Some(ResponseFile {
            name,
            contents: request.body.unwrap_or_default(),
            truncated: false,
        })
    }
}

impl ResponseView {
    pub fn file_named_after(&mut self, request_name: &str) -> ResponseFile {
        let content_type = self
            .content_type()
            .filter(|_| self.protobuf.decoded().is_none());
        let extension = ResponseFormat::file_extension(content_type, self.shown_body());
        ResponseFile {
            name: file_name(request_name, extension),
            contents: self.file_contents(),
            truncated: self.truncated,
        }
    }

    pub fn received_file_named_after(&self, request_name: &str) -> ResponseFile {
        let extension = ResponseFormat::file_extension(self.content_type(), &self.body);
        ResponseFile {
            name: file_name(request_name, extension),
            contents: self.body.clone(),
            truncated: self.truncated,
        }
    }

    fn content_type(&self) -> Option<&str> {
        find_header(&self.headers, CONTENT_TYPE).map(|header| header.value.as_str())
    }

    fn file_contents(&mut self) -> Vec<u8> {
        if self.shows_received_bytes() {
            self.body.clone()
        } else {
            self.display_text().into_bytes()
        }
    }

    fn shows_received_bytes(&self) -> bool {
        if self.protobuf.decoded().is_some() {
            return false;
        }
        let rearranged =
            self.format.has_layout() && (self.layout.is_pretty() || self.inspection.is_filtering());
        !rearranged || std::str::from_utf8(&self.body).is_err()
    }
}

fn file_name(request_name: &str, extension: &str) -> String {
    let stem = match request_name.trim() {
        "" => UNNAMED_STEM.to_string(),
        name => safe_stem(name),
    };
    format!("{stem}.{extension}")
}
