use std::ops::Range;

use eframe::egui::text::LayoutJob;
use eframe::egui::{Color32, FontId, TextFormat};
use requestor_core::response::ResponseFormat;
use requestor_core::variables::{TextSegment, TextSegments};

use super::tokens::{TokenKind, Tokens};
use super::SyntaxPalette;

pub struct VariablePalette<'a> {
    pub names: &'a [String],
    pub plain: Color32,
    pub known: Color32,
    pub unknown: Color32,
}

impl VariablePalette<'_> {
    fn color(&self, segment: &TextSegment<'_>) -> Color32 {
        match segment {
            TextSegment::Plain(_) => self.plain,
            _ if segment.is_known_in(self.names) => self.known,
            _ => self.unknown,
        }
    }
}

pub fn append_with_variables(
    job: &mut LayoutJob,
    text: &str,
    format: ResponseFormat,
    syntax: &SyntaxPalette,
    variables: &VariablePalette<'_>,
    font: &FontId,
) {
    let mut painter = Painter {
        job,
        syntax,
        variables,
        font,
    };
    match format {
        ResponseFormat::Json => {
            for line in text.split_inclusive('\n') {
                painter.append(line, format);
            }
        }
        _ => painter.append(text, format),
    }
}

struct Painter<'a> {
    job: &'a mut LayoutJob,
    syntax: &'a SyntaxPalette,
    variables: &'a VariablePalette<'a>,
    font: &'a FontId,
}

impl Painter<'_> {
    fn append(&mut self, text: &str, format: ResponseFormat) {
        let mut tokens = Tokens::new(text, format).peekable();
        let mut start = 0;
        for segment in TextSegments::new(text) {
            let end = start + segment.text().len();
            let is_plain = matches!(segment, TextSegment::Plain(_));
            while let Some((range, kind)) = tokens.next_if(|(range, _)| range.end <= end) {
                if is_plain {
                    self.token(text, range.start.max(start)..range.end, kind);
                }
            }
            if !is_plain {
                self.piece(segment.text(), self.variables.color(&segment));
            } else if let Some((range, kind)) = tokens.peek() {
                self.token(text, range.start.max(start)..end, *kind);
            }
            start = end;
        }
    }

    fn token(&mut self, text: &str, range: Range<usize>, kind: TokenKind) {
        let color = match kind {
            TokenKind::Text => self.variables.plain,
            kind => self.syntax.color(kind),
        };
        self.piece(text.get(range).unwrap_or_default(), color);
    }

    fn piece(&mut self, piece: &str, color: Color32) {
        if !piece.is_empty() {
            let format = TextFormat::simple(self.font.clone(), color);
            self.job.append(piece, 0.0, format);
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::text::LayoutJob;
    use eframe::egui::{Color32, FontId};
    use requestor_core::response::ResponseFormat;

    use super::{append_with_variables, SyntaxPalette, VariablePalette};

    const KNOWN: Color32 = Color32::BLUE;
    const UNKNOWN: Color32 = Color32::RED;

    fn painted(text: &str, format: ResponseFormat) -> Vec<(String, Color32)> {
        let names = ["id".to_string()];
        let variables = VariablePalette {
            names: &names,
            plain: Color32::WHITE,
            known: KNOWN,
            unknown: UNKNOWN,
        };
        let mut job = LayoutJob::default();
        append_with_variables(
            &mut job,
            text,
            format,
            &SyntaxPalette::dark(),
            &variables,
            &FontId::monospace(12.0),
        );
        assert_eq!(job.text, text);
        job.sections
            .iter()
            .map(|section| {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                (job.text[range].to_string(), section.format.color)
            })
            .collect()
    }

    #[test]
    fn variables_stand_out_inside_and_outside_of_strings() {
        let palette = SyntaxPalette::dark();
        let pieces = painted(r#"{"a{{id}}b": {{nope}}}"#, ResponseFormat::Json);
        let expected = [
            ("{", palette.punctuation),
            ("\"a", palette.key),
            ("{{id}}", KNOWN),
            ("b\"", palette.key),
            (":", palette.punctuation),
            (" ", Color32::WHITE),
            ("{{nope}}", UNKNOWN),
            ("}", palette.punctuation),
        ];
        assert_eq!(
            pieces,
            expected.map(|(text, color)| (text.to_string(), color))
        );
    }

    #[test]
    fn every_character_is_kept_in_any_format() {
        let text = "<a b=\"{{id}}\n\">\n  şu {{ x }} \"open\n{{id}}";
        for format in [
            ResponseFormat::Json,
            ResponseFormat::Xml,
            ResponseFormat::Text,
        ] {
            painted(text, format);
        }
    }

    #[test]
    fn an_unclosed_json_string_ends_with_its_line() {
        let pieces = painted("\"open\n1", ResponseFormat::Json);
        assert_eq!(
            pieces.last().unwrap(),
            &("1".to_string(), SyntaxPalette::dark().number)
        );
    }
}
