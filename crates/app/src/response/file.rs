use std::fmt;

use requestor_core::header::{find_header, CONTENT_TYPE};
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

impl ResponseView {
    pub fn file_named_after(&mut self, request_name: &str) -> ResponseFile {
        let stem = match request_name.trim() {
            "" => UNNAMED_STEM.to_string(),
            name => safe_stem(name),
        };
        let content_type =
            find_header(&self.headers, CONTENT_TYPE).map(|header| header.value.as_str());
        let extension = ResponseFormat::file_extension(content_type, &self.body);
        ResponseFile {
            name: format!("{stem}.{extension}"),
            contents: self.file_contents(),
            truncated: self.truncated,
        }
    }

    fn file_contents(&mut self) -> Vec<u8> {
        if self.shows_received_bytes() {
            self.body.clone()
        } else {
            self.display_text().into_bytes()
        }
    }

    fn shows_received_bytes(&self) -> bool {
        let rearranged =
            self.format.has_layout() && (self.layout.is_pretty() || self.inspection.is_filtering());
        !rearranged || std::str::from_utf8(&self.body).is_err()
    }
}
