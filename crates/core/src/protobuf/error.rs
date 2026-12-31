use std::fmt;

use super::records::MAX_VALUES;
use super::wire::WireProblem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaError {
    Unreadable {
        file: String,
        reason: String,
    },
    TooLarge {
        file: String,
    },
    Syntax {
        file: String,
        problem: SyntaxProblem,
    },
    UnknownType {
        field: String,
        type_name: String,
        missing_imports: Vec<String>,
    },
    RepeatedNumber {
        message: String,
        number: u32,
    },
    RepeatedName(String),
    NoMessages {
        file: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxProblem {
    pub line: usize,
    pub expected: String,
    pub found: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    UnknownMessage(String),
    Malformed(WireProblem),
    Mismatch { field: String },
    NotText { field: String },
    TooDeep { field: String },
    TooManyValues,
}

impl DecodeError {
    pub(super) fn mismatch() -> Self {
        DecodeError::Mismatch {
            field: String::new(),
        }
    }

    pub(super) fn inside(self, parent: &str) -> Self {
        let nested = |field: String| match field.as_str() {
            "" => parent.to_string(),
            _ => format!("{parent}.{field}"),
        };
        match self {
            DecodeError::Mismatch { field } => DecodeError::Mismatch {
                field: nested(field),
            },
            DecodeError::NotText { field } => DecodeError::NotText {
                field: nested(field),
            },
            DecodeError::Malformed(_) => DecodeError::Mismatch {
                field: parent.to_string(),
            },
            other => other,
        }
    }
}

impl fmt::Display for SchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemaError::Unreadable { file, reason } => {
                write!(formatter, "cannot read {file}: {reason}")
            }
            SchemaError::TooLarge { file } => {
                write!(formatter, "{file} is too large to be a .proto file")
            }
            SchemaError::Syntax { file, problem } => write!(
                formatter,
                "{file}, line {}: expected {}, found {}",
                problem.line, problem.expected, problem.found
            ),
            SchemaError::UnknownType {
                field,
                type_name,
                missing_imports,
            } => {
                write!(formatter, "{field} uses {type_name}, which is not defined")?;
                if missing_imports.is_empty() {
                    return Ok(());
                }
                write!(
                    formatter,
                    ". Not found next to the schema: {}",
                    missing_imports.join(", ")
                )
            }
            SchemaError::RepeatedNumber { message, number } => {
                write!(
                    formatter,
                    "{message} uses field number {number} more than once"
                )
            }
            SchemaError::RepeatedName(name) => {
                write!(formatter, "{name} is defined more than once")
            }
            SchemaError::NoMessages { file } => write!(formatter, "{file} defines no message"),
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::UnknownMessage(name) => {
                write!(formatter, "{name} is not defined in the schema")
            }
            DecodeError::Malformed(problem) => problem.fmt(formatter),
            DecodeError::Mismatch { field } => {
                write!(formatter, "{field} does not match the schema")
            }
            DecodeError::NotText { field } => {
                write!(formatter, "{field} is not valid UTF-8 text")
            }
            DecodeError::TooManyValues => write!(
                formatter,
                "the body holds more than {MAX_VALUES} values, too many to show"
            ),
            DecodeError::TooDeep { field } => write!(formatter, "{field} is nested too deeply"),
        }
    }
}

impl std::error::Error for SchemaError {}

impl std::error::Error for DecodeError {}

impl From<WireProblem> for DecodeError {
    fn from(problem: WireProblem) -> Self {
        DecodeError::Malformed(problem)
    }
}
