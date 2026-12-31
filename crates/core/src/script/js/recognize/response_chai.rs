use super::super::syntax::Expr;
use super::chai::Link;
use super::condition::{compare, compare_with};
use super::Recognizer;
use crate::script::{Comparison, Condition, JsonPath, Operand, Subject};

const STATUS_NAMES: [(&str, u16); 12] = [
    ("OK", 200),
    ("Created", 201),
    ("Accepted", 202),
    ("No Content", 204),
    ("Not Modified", 304),
    ("Bad Request", 400),
    ("Unauthorized", 401),
    ("Forbidden", 403),
    ("Not Found", 404),
    ("Conflict", 409),
    ("Too Many Requests", 429),
    ("Internal Server Error", 500),
];
const STATUS_WORDS: [(&str, u16); 7] = [
    ("ok", 200),
    ("accepted", 202),
    ("badRequest", 400),
    ("unauthorized", 401),
    ("forbidden", 403),
    ("notFound", 404),
    ("rateLimited", 429),
];
const STATUS_RANGES: [(&str, u16, u16); 6] = [
    ("info", 100, 200),
    ("success", 200, 300),
    ("redirection", 300, 400),
    ("clientError", 400, 500),
    ("serverError", 500, 600),
    ("error", 400, 600),
];

impl Recognizer {
    pub(super) fn response_claim(&self, link: &Link) -> Option<Vec<Condition>> {
        match link.arguments {
            None => response_word(link.word),
            Some(arguments) => self
                .response_call(link.word, arguments)
                .map(|condition| vec![condition]),
        }
    }

    fn response_call(&self, word: &str, arguments: &[Expr]) -> Option<Condition> {
        match (word, arguments) {
            ("status", [Expr::Text(name)]) => {
                Some(status(Comparison::Is, code_of(&STATUS_NAMES, name)?))
            }
            ("status", [code]) => self.expected(Subject::Status, Some(code)),
            ("header", [Expr::Text(name), rest @ ..]) => {
                self.expected(Subject::Header(name.clone()), rest.first())
            }
            ("body", [text]) => self.expected(Subject::Body, Some(text)),
            ("jsonBody", []) => self.expected(Subject::Json(JsonPath::default()), None),
            ("jsonBody", [Expr::Text(path), rest @ ..]) => {
                self.expected(Subject::Json(JsonPath::parse(path)?), rest.first())
            }
            _ => None,
        }
    }

    fn expected(&self, subject: Subject, value: Option<&Expr>) -> Option<Condition> {
        let Some(value) = value else {
            return Some(compare(subject, Comparison::Exists, None));
        };
        let operand = self.operand_for(&subject, value)?;
        Some(compare_with(subject, Comparison::Is, operand))
    }
}

fn response_word(word: &str) -> Option<Vec<Condition>> {
    if let Some(code) = code_of(&STATUS_WORDS, word) {
        return Some(vec![status(Comparison::Is, code)]);
    }
    if let Some((_, from, to)) = STATUS_RANGES.iter().find(|(name, _, _)| *name == word) {
        return Some(vec![
            status(Comparison::AtLeast, *from),
            status(Comparison::Below, *to),
        ]);
    }
    match word {
        "json" => Some(vec![compare(
            Subject::Json(JsonPath::default()),
            Comparison::Exists,
            None,
        )]),
        "withBody" => Some(vec![compare(Subject::Body, Comparison::IsNotEmpty, None)]),
        _ => None,
    }
}

fn code_of(names: &[(&str, u16)], wanted: &str) -> Option<u16> {
    names
        .iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, code)| *code)
}

fn status(comparison: Comparison, code: u16) -> Condition {
    compare_with(Subject::Status, comparison, Operand::Literal(code.into()))
}
