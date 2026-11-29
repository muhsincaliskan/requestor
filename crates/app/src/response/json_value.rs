use requestor_core::json_tree::JsonNode;

use super::ResponseBuffer;

const QUOTE: char = '"';
const ESCAPE: char = '\\';
const KEY_SEPARATOR: char = ':';
const TRAILING_COMMA: char = ',';
const CLOSERS: [char; 2] = ['}', ']'];

impl ResponseBuffer {
    pub fn line_at(&self, row: usize) -> &str {
        self.text()[self.line_span(row)].trim()
    }

    pub fn value_at(&self, row: usize, closing: Option<usize>) -> Option<String> {
        let line = self.line_span(row);
        let start = line.start + value_start(&self.text()[line.clone()])?;
        let end = closing.map_or(line.end, |close| self.line_span(close).end);
        let raw = self.text()[start..end]
            .trim()
            .trim_end_matches(TRAILING_COMMA)
            .trim_end();
        if raw.is_empty() || raw.starts_with(CLOSERS) {
            return None;
        }
        let parsed = raw
            .starts_with(QUOTE)
            .then(|| JsonNode::parse(raw))
            .flatten();
        let text = parsed.as_ref().and_then(JsonNode::as_text).unwrap_or(raw);
        Some(text.to_string())
    }
}

fn value_start(line: &str) -> Option<usize> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    if !rest.starts_with(QUOTE) {
        return Some(indent);
    }
    let key_end = indent + string_end(rest)?;
    let value = line[key_end..].trim_start().strip_prefix(KEY_SEPARATOR);
    Some(value.map_or(indent, |value| line.len() - value.trim_start().len()))
}

fn string_end(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices().skip(1) {
        match (escaped, character) {
            (true, _) => escaped = false,
            (false, ESCAPE) => escaped = true,
            (false, QUOTE) => return Some(index + QUOTE.len_utf8()),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::response::{BodyFolds, ResponseBuffer};

    #[test]
    fn values_come_without_key_quotes_or_trailing_commas() {
        let buffer = ResponseBuffer::from_text(
            "{\n  \"token\": \"a\\\"b:c\",\n  \"n\": 42,\n  \"list\": [\n    \"x\"\n  ]\n}"
                .to_string(),
        );
        let folds = BodyFolds::of_json(&buffer);
        assert_eq!(buffer.value_at(1, None).as_deref(), Some("a\"b:c"));
        assert_eq!(buffer.value_at(2, None).as_deref(), Some("42"));
        assert_eq!(
            buffer.value_at(3, folds.closing_of(3)).as_deref(),
            Some("[\n    \"x\"\n  ]")
        );
        assert_eq!(buffer.value_at(4, None).as_deref(), Some("x"));
        assert_eq!(buffer.value_at(5, None), None);
        assert_eq!(buffer.line_at(2), "\"n\": 42,");
    }

    #[test]
    fn a_long_value_split_across_rows_is_copied_whole() {
        let long = "v".repeat(5_000);
        let buffer = ResponseBuffer::from_text(format!("{{\n  \"jwt\": \"{long}\"\n}}"));
        assert!(buffer.row_count() > 3);
        assert_eq!(buffer.value_at(2, None).as_deref(), Some(long.as_str()));
    }
}
