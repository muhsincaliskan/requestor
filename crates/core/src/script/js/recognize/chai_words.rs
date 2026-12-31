use serde_json::Value;

use super::condition::{compare, compare_with};
use crate::script::{Comparison, Condition, Operand, Subject};

pub(super) fn word_claim(subject: Subject, word: &str) -> Option<Vec<Condition>> {
    let literal = |value: Value| Operand::Literal(value);
    let is = |value| compare_with(subject.clone(), Comparison::Is, literal(value));
    Some(vec![match word {
        "true" => is(Value::Bool(true)),
        "false" => is(Value::Bool(false)),
        "null" => is(Value::Null),
        "ok" => compare(subject, Comparison::IsTruthy, None),
        "undefined" => compare(subject, Comparison::NotExists, None),
        "exist" => existing(subject),
        "empty" => compare(subject, Comparison::IsEmpty, None),
        _ => return None,
    }])
}

fn existing(subject: Subject) -> Condition {
    let exists = compare(subject.clone(), Comparison::Exists, None);
    if !matches!(subject, Subject::Json(_)) {
        return exists;
    }
    let is_not_null = compare_with(subject, Comparison::IsNot, Operand::Literal(Value::Null));
    Condition::All(vec![exists, is_not_null])
}

pub(super) fn comparison_word(word: &str) -> Option<Comparison> {
    Some(match word {
        "eql" | "equal" | "equals" | "eq" => Comparison::Is,
        "include" | "includes" | "contain" | "contains" | "string" => Comparison::Contains,
        "above" | "greaterThan" | "gt" => Comparison::Above,
        "below" | "lessThan" | "lt" => Comparison::Below,
        "least" | "gte" => Comparison::AtLeast,
        "most" | "lte" => Comparison::AtMost,
        _ => return None,
    })
}
