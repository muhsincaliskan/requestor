use std::ops::Range;

use super::ResponseBuffer;

const QUOTE: char = '"';
const ESCAPE: char = '\\';
const WORD_BREAKS: [char; 12] = ['"', '\'', '{', '}', '[', ']', '(', ')', ',', ':', ';', '='];

impl ResponseBuffer {
    pub fn word_around(&self, row: usize, offset: usize) -> Range<usize> {
        let line = self.line_span(row);
        let text = &self.text()[line.clone()];
        let within = offset.clamp(line.start, line.end) - line.start;
        let word = quoted_around(text, within).unwrap_or_else(|| bare_word_around(text, within));
        line.start + word.start..line.start + word.end
    }
}

fn quoted_around(text: &str, within: usize) -> Option<Range<usize>> {
    let mut open: Option<usize> = None;
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        match (open, escaped, character) {
            (Some(_), true, _) => escaped = false,
            (Some(_), false, ESCAPE) => escaped = true,
            (Some(start), false, QUOTE) => {
                let inner = start + QUOTE.len_utf8()..index;
                if (start..=index).contains(&within) {
                    return (!inner.is_empty()).then_some(inner);
                }
                open = None;
            }
            (None, _, QUOTE) => open = Some(index),
            _ => {}
        }
    }
    None
}

fn bare_word_around(text: &str, within: usize) -> Range<usize> {
    let is_word = |character: char| !character.is_whitespace() && !WORD_BREAKS.contains(&character);
    let start = text[..within]
        .char_indices()
        .rev()
        .find(|(_, character)| !is_word(*character))
        .map_or(0, |(index, character)| index + character.len_utf8());
    let end = text[within..]
        .char_indices()
        .find(|(_, character)| !is_word(*character))
        .map_or(text.len(), |(index, _)| within + index);
    start..end
}

#[cfg(test)]
mod tests {
    use crate::response::ResponseBuffer;

    fn word(buffer: &ResponseBuffer, row: usize, column: usize) -> &str {
        let range = buffer.word_around(row, buffer.offset_at(row, column));
        &buffer.text()[range]
    }

    #[test]
    fn a_double_click_inside_quotes_takes_the_whole_string() {
        let buffer = ResponseBuffer::from_text(
            "{\n  \"message\": \"hello wörld \\\"x\\\"\",\n  \"count\": 42,\n  \"ok\": true\n}"
                .to_string(),
        );
        assert_eq!(word(&buffer, 1, 4), "message");
        assert_eq!(word(&buffer, 1, 20), "hello wörld \\\"x\\\"");
        assert_eq!(word(&buffer, 1, 15), "hello wörld \\\"x\\\"");
        assert_eq!(word(&buffer, 2, 12), "42");
        assert_eq!(word(&buffer, 3, 9), "true");
    }

    #[test]
    fn plain_text_selects_the_word_under_the_pointer() {
        let buffer = ResponseBuffer::from_text("status=ready; id 7f-3a.b".to_string());
        assert_eq!(word(&buffer, 0, 2), "status");
        assert_eq!(word(&buffer, 0, 9), "ready");
        assert_eq!(word(&buffer, 0, 19), "7f-3a.b");
        assert_eq!(word(&buffer, 0, 6), "status");
    }
}
