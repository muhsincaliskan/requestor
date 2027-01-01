mod checks;
mod finding;
mod outline;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

use serde_json::Value;

use super::document::Document;
use crate::import::ImportError;
use crate::yaml::{self, Place, Places};
use finding::Findings;

pub use outline::{ApiOutline, OutlinedOperation};

const JSON_START: char = '{';
const JSON_CHARACTER_ESCAPE: &str = "\\u";
const SAME_LENGTH_STAND_IN: &str = "__";
const SERDE_POSITION_MARK: &str = " at line ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentProblem {
    pub place: Place,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DocumentReview {
    pub outline: Option<ApiOutline>,
    pub problems: Vec<DocumentProblem>,
}

impl DocumentReview {
    pub fn of(text: &str) -> Self {
        if text.trim().is_empty() {
            return DocumentReview::default();
        }
        let root = match read_tree(text) {
            Ok(root) => root,
            Err(problem) => return DocumentReview::stopped_by(problem),
        };
        let mut findings = Findings::default();
        let outline = match Document::parse(&root) {
            Ok(_) => {
                checks::run(&root, &mut findings);
                Some(ApiOutline::of(&root))
            }
            Err(error) => {
                findings.add("", reason_of(error));
                None
            }
        };
        DocumentReview::located(text, outline, findings)
    }

    fn stopped_by(problem: DocumentProblem) -> Self {
        DocumentReview {
            outline: None,
            problems: vec![problem],
        }
    }

    fn located(text: &str, mut outline: Option<ApiOutline>, findings: Findings) -> Self {
        let operations = outline.iter().flat_map(|outline| &outline.operations);
        let pointers = operations.map(|operation| operation.pointer.as_str());
        let places = Places::find(&scannable(text), pointers.chain(findings.pointers()));
        if let Some(outline) = &mut outline {
            outline.locate(&places);
        }
        DocumentReview {
            outline,
            problems: findings.into_problems(&places),
        }
    }
}

pub fn is_json(text: &str) -> bool {
    text.trim_start().starts_with(JSON_START)
}

fn scannable(text: &str) -> Cow<'_, str> {
    if is_json(text) && text.contains(JSON_CHARACTER_ESCAPE) {
        text.replace(JSON_CHARACTER_ESCAPE, SAME_LENGTH_STAND_IN)
            .into()
    } else {
        text.into()
    }
}

fn read_tree(text: &str) -> Result<Value, DocumentProblem> {
    if !is_json(text) {
        return yaml::parse(text).map_err(|problem| DocumentProblem {
            place: problem.place,
            message: problem.reason,
        });
    }
    serde_json::from_str(text).map_err(|error| DocumentProblem {
        place: Place {
            line: error.line(),
            column: error.column(),
        },
        message: without_position(&error.to_string()).to_string(),
    })
}

fn without_position(message: &str) -> &str {
    message
        .split_once(SERDE_POSITION_MARK)
        .map_or(message, |(reason, _)| reason)
}

fn reason_of(error: ImportError) -> String {
    match error {
        ImportError::UnsupportedFormat(reason) => reason,
        other => other.to_string(),
    }
}
