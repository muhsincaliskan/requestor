use requestor_core::response::ResponseFormat;
use requestor_core::text_diff::LineDiff;

use super::protobuf::ProtobufBody;
use super::{ResponseView, BYTES_PER_MEGABYTE};

const MAX_COMPARED_BYTES: usize = 2 * BYTES_PER_MEGABYTE;

pub struct ComparisonBase {
    body: Vec<u8>,
    format: ResponseFormat,
    is_protobuf: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesUnavailable {
    Binary,
    TooLarge,
}

impl ComparisonBase {
    fn text(&self, protobuf: &ProtobufBody) -> Option<String> {
        if self.is_protobuf {
            return protobuf.selection.json_of(&self.body);
        }
        Some(comparable_text(&self.body, self.format))
    }
}

pub(super) fn comparable_text(body: &[u8], format: ResponseFormat) -> String {
    let text = String::from_utf8_lossy(body);
    if format.has_layout() {
        return format.laid_out(&text);
    }
    text.into_owned()
}

impl ResponseView {
    pub fn with_previous(mut self, previous: Option<ComparisonBase>) -> Self {
        self.previous = previous;
        self
    }

    pub fn has_previous(&self) -> bool {
        self.previous.is_some() || self.changes.is_some()
    }

    pub fn keep_only_for_comparison(&mut self) {
        self.release_display();
        if !self.is_comparable() {
            self.body = Vec::new();
            self.protobuf.forget_decoded();
            self.body_dropped = true;
        }
    }

    fn is_comparable(&self) -> bool {
        let is_readable = self.is_protobuf || self.format != ResponseFormat::Binary;
        !self.body_dropped && is_readable && self.is_small_enough()
    }

    pub fn into_comparison_base(self) -> Option<ComparisonBase> {
        self.is_comparable().then_some(ComparisonBase {
            body: self.body,
            format: self.format,
            is_protobuf: self.is_protobuf,
        })
    }

    pub fn changes(&mut self) -> Result<&LineDiff, ChangesUnavailable> {
        if self.format == ResponseFormat::Binary {
            return Err(ChangesUnavailable::Binary);
        }
        if self.changes.is_none() {
            let previous = self.previous.take();
            self.changes = previous
                .as_ref()
                .map(|previous| self.compared_with(previous));
            self.previous = previous.filter(|_| self.is_protobuf);
        }
        match &self.changes {
            Some(Ok(diff)) => Ok(diff),
            Some(Err(reason)) => Err(*reason),
            None => Err(ChangesUnavailable::TooLarge),
        }
    }

    fn compared_with(&self, previous: &ComparisonBase) -> Result<LineDiff, ChangesUnavailable> {
        if !self.is_small_enough() {
            return Err(ChangesUnavailable::TooLarge);
        }
        let current = comparable_text(self.shown_body(), self.format);
        let previous = previous
            .text(&self.protobuf)
            .ok_or(ChangesUnavailable::Binary)?;
        LineDiff::between(&previous, &current).ok_or(ChangesUnavailable::TooLarge)
    }

    fn is_small_enough(&self) -> bool {
        self.shown_body().len() <= MAX_COMPARED_BYTES
    }
}
