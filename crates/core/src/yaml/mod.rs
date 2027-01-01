mod anchors;
mod builder;
mod mapping;
mod scalar;
#[cfg(test)]
mod tests;

use std::fmt;

use saphyr_parser::{Marker, Parser, ScanError};
use serde_json::Value;

use builder::TreeBuilder;

const MAX_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YamlProblem {
    pub line: usize,
    pub column: usize,
    pub reason: String,
}

impl YamlProblem {
    fn at(marker: Marker, reason: impl Into<String>) -> Self {
        YamlProblem {
            line: marker.line(),
            column: marker.col() + 1,
            reason: reason.into(),
        }
    }

    fn too_deep(marker: Marker) -> Self {
        YamlProblem::at(marker, "the YAML is nested too deeply")
    }
}

impl From<ScanError> for YamlProblem {
    fn from(error: ScanError) -> Self {
        YamlProblem::at(*error.marker(), error.info())
    }
}

impl fmt::Display for YamlProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let YamlProblem {
            line,
            column,
            reason,
        } = self;
        write!(formatter, "{reason} at line {line} column {column}")
    }
}

impl std::error::Error for YamlProblem {}

pub fn parse(text: &str) -> Result<Value, YamlProblem> {
    let mut builder = TreeBuilder::default();
    for event in Parser::new_from_str(text) {
        let (event, span) = event?;
        builder.accept(event, span.start)?;
    }
    Ok(builder.into_root())
}
