use serde_json::Value;

use super::super::syntax::Expr;
use super::normalize::{self, expressible, normalized};
use super::value::variable_ref;
use super::Recognizer;
use crate::script::{Comparison, Condition, JsonKind, Operand, Phase, Subject, VariableTarget};

const HEADER_PRESENCE_CALL: &str = "pm.response.headers.has";
const VARIABLE_PRESENCE_CALLS: [(&str, VariableTarget); 3] = [
    ("pm.variables.has", VariableTarget::Request),
    ("pm.environment.has", VariableTarget::Environment),
    ("pm.collectionVariables.has", VariableTarget::Collection),
];
const EMPTY_CALL: &str = "_.isEmpty";
const INCLUDES: &str = "includes";
const LEGACY_HAS: &str = "has";
const IS_ARRAY_CALL: &str = "Array.isArray";
const UNDEFINED: &str = "undefined";

impl Recognizer {
    pub(super) fn condition(&self, expression: &Expr) -> Option<Condition> {
        expressible(normalized(self.raw_condition(expression)?))
    }

    fn raw_condition(&self, expression: &Expr) -> Option<Condition> {
        match expression {
            Expr::Group(inner) => self.raw_condition(inner),
            Expr::Name(name) if self.aliases.condition(name).is_some() => {
                self.aliases.condition(name).cloned()
            }
            Expr::Binary("&&", left, right) => Some(Condition::All(vec![
                self.raw_condition(left)?,
                self.raw_condition(right)?,
            ])),
            Expr::Binary("||", left, right) => Some(Condition::Any(vec![
                self.raw_condition(left)?,
                self.raw_condition(right)?,
            ])),
            Expr::Not(inner) => self.negation(inner),
            Expr::Binary(operator, left, right) => self.binary(operator, left, right),
            other => self.call_condition(other),
        }
    }

    fn negation(&self, inner: &Expr) -> Option<Condition> {
        if let Expr::Not(twice) = inner {
            if let Some(condition) = self.truthy(twice) {
                return Some(condition);
            }
        }
        if !matches!(inner, Expr::Group(_)) {
            if let Some(condition) = self.call_condition(inner) {
                return Some(normalize::negated(condition));
            }
        }
        Some(Condition::Not(Box::new(self.raw_condition(inner)?)))
    }

    fn binary(&self, operator: &str, left: &Expr, right: &Expr) -> Option<Condition> {
        let Some(subject) = self.subject(left) else {
            self.subject(right)?;
            self.operand(left)?;
            return self.binary(mirrored(operator)?, right, left);
        };
        if right.path().as_deref() == Some(UNDEFINED) {
            let comparison = match operator {
                "===" | "==" => Comparison::NotExists,
                "!==" | "!=" => Comparison::Exists,
                _ => return None,
            };
            return Some(compare(subject, comparison, None));
        }
        let literal = self.literal(right);
        if literal.as_ref().is_some_and(Value::is_null) && !is_strict(operator) {
            return missing(subject, operator);
        }
        if self.is_unsafe_guard(&subject, operator, literal.as_ref()) {
            return None;
        }
        let comparison = match operator {
            "===" | "==" => Comparison::Is,
            "!==" | "!=" => Comparison::IsNot,
            ">" => Comparison::Above,
            "<" => Comparison::Below,
            ">=" => Comparison::AtLeast,
            "<=" => Comparison::AtMost,
            _ => return None,
        };
        let operand = self.operand_for(&subject, right)?;
        Some(compare(subject, comparison, Some(operand)))
    }

    fn is_unsafe_guard(&self, subject: &Subject, operator: &str, value: Option<&Value>) -> bool {
        self.phase == Phase::BeforeRequest
            && is_strict(operator)
            && subject.is_variable()
            && value.is_some_and(|value| !value.is_string())
    }

    fn call_condition(&self, expression: &Expr) -> Option<Condition> {
        if let Some((kind, value)) = kind_call(expression) {
            let subject = self.subject(value).filter(|found| !found.is_variable())?;
            return Some(compare(subject, Comparison::IsKind(kind), None));
        }
        let contains = expression
            .method_call(INCLUDES)
            .or_else(|| self.legacy_has(expression));
        if let Some((object, [needle])) = contains {
            if let Expr::List(items) = object {
                return self.one_of(self.subject(needle)?, items)?.pop();
            }
            return Some(compare(
                self.subject(object)?,
                Comparison::Contains,
                Some(self.operand(needle)?),
            ));
        }
        if let Some([value]) = expression.call_of(EMPTY_CALL) {
            return Some(compare(self.subject(value)?, Comparison::IsEmpty, None));
        }
        if let Some([Expr::Text(name)]) = expression.call_of(HEADER_PRESENCE_CALL) {
            let subject = Subject::Header(name.clone());
            return Some(compare(subject, Comparison::Exists, None));
        }
        if let Some(variable) = variable_ref(expression, &VARIABLE_PRESENCE_CALLS) {
            let subject = Subject::Variable(variable);
            return Some(compare(subject, Comparison::Exists, None));
        }
        self.truthy(expression)
    }

    fn truthy(&self, expression: &Expr) -> Option<Condition> {
        match self.subject(expression)? {
            Subject::Variable(_) if self.phase == Phase::BeforeRequest => None,
            Subject::Count(path) => Some(compare_with(
                Subject::Count(path),
                Comparison::IsNot,
                Operand::Literal(Value::from(0)),
            )),
            subject => Some(compare(subject, Comparison::IsTruthy, None)),
        }
    }

    fn legacy_has<'a>(&self, expression: &'a Expr) -> Option<(&'a Expr, &'a [Expr])> {
        expression
            .method_call(LEGACY_HAS)
            .filter(|(object, _)| self.subject(object) == Some(Subject::Body))
    }
}

fn missing(subject: Subject, operator: &str) -> Option<Condition> {
    if matches!(subject, Subject::Json(_)) {
        let is_null = compare_with(
            subject.clone(),
            Comparison::Is,
            Operand::Literal(Value::Null),
        );
        let missing = Condition::Any(vec![compare(subject, Comparison::NotExists, None), is_null]);
        return match operator {
            "==" => Some(missing),
            "!=" => Some(normalize::negated_parts(missing)),
            _ => None,
        };
    }
    let comparison = match operator {
        "==" => Comparison::NotExists,
        "!=" => Comparison::Exists,
        _ => return None,
    };
    Some(compare(subject, comparison, None))
}

fn mirrored(operator: &str) -> Option<&str> {
    Some(match operator {
        "===" | "==" | "!==" | "!=" => operator,
        ">" => "<",
        "<" => ">",
        ">=" => "<=",
        "<=" => ">=",
        _ => return None,
    })
}

fn kind_call(expression: &Expr) -> Option<(JsonKind, &Expr)> {
    if let Some([value]) = expression.call_of(IS_ARRAY_CALL) {
        return Some((JsonKind::List, value));
    }
    JsonKind::all().find_map(|kind| match expression.call_of(kind.test_call())? {
        [value] => Some((kind, value)),
        _ => None,
    })
}

fn is_strict(operator: &str) -> bool {
    matches!(operator, "===" | "!==")
}

pub(super) fn is_boolean(expression: &Expr) -> bool {
    match expression {
        Expr::Group(inner) => is_boolean(inner),
        Expr::Binary("&&" | "||", left, right) => is_boolean(left) && is_boolean(right),
        Expr::Binary(..) | Expr::Not(_) | Expr::Call(..) => true,
        _ => false,
    }
}

pub(super) fn compare_with(
    subject: Subject,
    comparison: Comparison,
    operand: Operand,
) -> Condition {
    compare(subject, comparison, Some(operand))
}

pub(super) fn compare(
    subject: Subject,
    comparison: Comparison,
    operand: Option<Operand>,
) -> Condition {
    Condition::Compare {
        subject,
        comparison,
        operand,
    }
}
