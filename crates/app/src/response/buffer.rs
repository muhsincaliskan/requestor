use std::ops::Range;

pub use requestor_core::settings::BYTES_PER_MEGABYTE;
const MAX_ROW_BYTES: usize = 2_000;
const LINE_BREAK: u8 = b'\n';

pub struct ResponseBuffer {
    text: String,
    row_starts: Vec<usize>,
}

impl ResponseBuffer {
    pub fn from_text(text: String) -> Self {
        let mut row_starts = Vec::new();
        let mut line_start = 0;
        for (position, _) in text.match_indices(LINE_BREAK as char) {
            push_rows(&text, line_start, position, &mut row_starts);
            line_start = position + 1;
        }
        if line_start < text.len() {
            push_rows(&text, line_start, text.len(), &mut row_starts);
        }
        ResponseBuffer { text, row_starts }
    }

    pub fn row_count(&self) -> usize {
        self.row_starts.len()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn row(&self, index: usize) -> &str {
        let start = self.row_starts[index];
        let end = self
            .row_starts
            .get(index + 1)
            .map_or(self.text.len(), |next| *next);
        self.text[start..end].trim_end_matches(['\r', '\n'])
    }

    pub fn row_span(&self, index: usize) -> Range<usize> {
        let start = self.row_starts[index];
        start..start + self.row(index).len()
    }

    pub fn offset_at(&self, index: usize, column: usize) -> usize {
        let row = self.row(index);
        let within = row
            .char_indices()
            .nth(column)
            .map_or(row.len(), |(offset, _)| offset);
        self.row_starts[index] + within
    }

    pub fn column_at(&self, index: usize, offset: usize) -> usize {
        let span = self.row_span(index);
        let end = offset.clamp(span.start, span.end);
        self.text[span.start..end].chars().count()
    }

    pub fn is_whole_line(&self, index: usize) -> bool {
        self.starts_line(index) && (index + 1 == self.row_count() || self.starts_line(index + 1))
    }

    pub fn line_span(&self, index: usize) -> Range<usize> {
        let first = (0..=index)
            .rev()
            .find(|row| self.starts_line(*row))
            .unwrap_or(0);
        let last = (index + 1..self.row_count())
            .find(|row| self.starts_line(*row))
            .map_or(self.row_count() - 1, |next| next - 1);
        self.row_starts[first]..self.row_span(last).end
    }

    fn starts_line(&self, index: usize) -> bool {
        let start = self.row_starts[index];
        start == 0 || self.text.as_bytes()[start - 1] == LINE_BREAK
    }

    pub fn rows_containing(&self, needle: &str) -> Vec<usize> {
        let needle = needle.to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        (0..self.row_count())
            .filter(|index| self.row(*index).to_lowercase().contains(&needle))
            .collect()
    }
}

fn push_rows(text: &str, line_start: usize, line_end: usize, row_starts: &mut Vec<usize>) {
    let mut start = line_start;
    row_starts.push(start);
    while line_end - start > MAX_ROW_BYTES {
        let mut cut = start + MAX_ROW_BYTES;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        row_starts.push(cut);
        start = cut;
    }
}

#[cfg(test)]
mod tests {
    use super::{ResponseBuffer, MAX_ROW_BYTES};

    #[test]
    fn indexes_lines_with_or_without_a_trailing_newline() {
        let buffer = ResponseBuffer::from_text("a\nbb\nccc\n".to_string());
        assert_eq!(buffer.row_count(), 3);
        assert_eq!(buffer.row(0), "a");
        assert_eq!(buffer.row(2), "ccc");
        let open = ResponseBuffer::from_text("a\nb".to_string());
        assert_eq!(open.row_count(), 2);
        assert_eq!(open.row(1), "b");
    }

    #[test]
    fn keeps_blank_lines_and_strips_carriage_returns() {
        let buffer = ResponseBuffer::from_text("a\r\n\r\nb\r\n".to_string());
        assert_eq!(buffer.row_count(), 3);
        assert_eq!(buffer.row(0), "a");
        assert_eq!(buffer.row(1), "");
        assert_eq!(buffer.row(2), "b");
    }

    #[test]
    fn empty_text_has_no_rows() {
        assert_eq!(ResponseBuffer::from_text(String::new()).row_count(), 0);
    }

    #[test]
    fn very_long_lines_are_split_on_character_boundaries() {
        let line = "é".repeat(MAX_ROW_BYTES);
        let buffer = ResponseBuffer::from_text(format!("{line}\nshort"));
        assert_eq!(buffer.row_count(), 3);
        let rejoined: String = (0..2).map(|index| buffer.row(index)).collect();
        assert_eq!(rejoined, line);
        assert!(buffer.row(0).len() <= MAX_ROW_BYTES);
        assert_eq!(buffer.row(2), "short");
    }

    #[test]
    fn finds_rows_case_insensitively() {
        let buffer = ResponseBuffer::from_text("Alpha\nbeta\nALPHABET\n".to_string());
        assert_eq!(buffer.rows_containing("alpha"), [0, 2]);
        assert!(buffer.rows_containing("").is_empty());
        assert!(buffer.rows_containing("gamma").is_empty());
    }
}
