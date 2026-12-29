use std::ops::Range;

use serde::de::IgnoredAny;

use crate::variables::{TextSegment, TextSegments};

const STAND_IN: &str = "1";
const UNFINISHED: &str = "the JSON ends too early";
const POSITION_MARK: &str = " at line ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonProblem {
    pub line: usize,
    pub column: usize,
    pub reason: String,
}

impl JsonProblem {
    pub fn find(text: &str) -> Option<Self> {
        if text.trim().is_empty() {
            return None;
        }
        let template = Template::of(text);
        let error = serde_json::from_str::<IgnoredAny>(&template.stand_in).err()?;
        let offset = offset_of(&template.stand_in, error.line(), error.column());
        if !error.is_eof() && template.is_decided_by_a_variable(offset) {
            return None;
        }
        let described = error.to_string();
        let reason = match described.split_once(POSITION_MARK) {
            _ if error.is_eof() => UNFINISHED,
            Some((reason, _)) => reason,
            None => &described,
        };
        let (line, column) = place_of(text, offset);
        Some(JsonProblem {
            line,
            column,
            reason: reason.to_string(),
        })
    }
}

struct Template {
    stand_in: String,
    variables: Vec<Range<usize>>,
}

impl Template {
    fn of(text: &str) -> Self {
        let mut template = Template {
            stand_in: String::with_capacity(text.len()),
            variables: Vec::new(),
        };
        for segment in TextSegments::new(text) {
            let start = template.stand_in.len();
            match segment {
                TextSegment::Plain(plain) => template.stand_in.push_str(plain),
                TextSegment::Placeholder { literal, .. } => {
                    template.stand_in.push_str(&STAND_IN.repeat(literal.len()));
                    template.variables.push(start..template.stand_in.len());
                }
            }
        }
        template
    }

    fn is_decided_by_a_variable(&self, offset: usize) -> bool {
        self.variables
            .iter()
            .any(|variable| (variable.start..=variable.end).contains(&offset))
    }
}

fn offset_of(text: &str, line: usize, column: usize) -> usize {
    let line_start: usize = text
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum();
    (line_start + column.saturating_sub(1)).min(text.len())
}

fn place_of(text: &str, offset: usize) -> (usize, usize) {
    let before = String::from_utf8_lossy(&text.as_bytes()[..offset]);
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |line| line.chars().count())
        + 1;
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::JsonProblem;

    #[test]
    fn valid_and_empty_texts_have_no_problem() {
        for text in ["", "  \n", "{}", r#"{"a":[1,"b",null]}"#, "42"] {
            assert_eq!(JsonProblem::find(text), None, "{text}");
        }
    }

    #[test]
    fn the_first_mistake_is_located() {
        let problem = JsonProblem::find("{\n  \"a\": 1\n  \"b\": 2\n}").unwrap();
        assert_eq!((problem.line, problem.column), (3, 3));
        assert_eq!(problem.reason, "expected `,` or `}`");
    }

    #[test]
    fn columns_count_characters() {
        let problem = JsonProblem::find("{\"şehir\": x}").unwrap();
        assert_eq!((problem.line, problem.column), (1, 11));
    }

    #[test]
    fn variables_can_stand_for_any_part() {
        for text in [
            r#"{"id": {{id}}, "name": "{{name}}"}"#,
            r#"{"total": 1{{digits}}.5}"#,
            r#"{ {{pair}} }"#,
            r#"{ {{key}}: 1 }"#,
            r#"{"a": 1 {{more}} }"#,
            r#"[{{items}}]"#,
            "{{whole_body}}",
        ] {
            assert_eq!(JsonProblem::find(text), None, "{text}");
        }
    }

    #[test]
    fn a_variable_name_across_lines_does_not_shift_the_place() {
        let problem = JsonProblem::find("{\"a\": {{x\ny}},\n\"b\" 2}").unwrap();
        assert_eq!((problem.line, problem.column), (3, 5));
    }

    #[test]
    fn mistakes_next_to_variables_are_still_found() {
        let problem = JsonProblem::find("{\"a\": {{id}}\n\"b\": 2}").unwrap();
        assert_eq!((problem.line, problem.column), (2, 1));
        let unfinished = JsonProblem::find(r#"{"a": "{{id}}""#).unwrap();
        assert_eq!(unfinished.reason, super::UNFINISHED);
    }
}
