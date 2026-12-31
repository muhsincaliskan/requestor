use super::super::syntax::Expr;
use super::normalize::{self, expressible, normalized};
use super::value::{literal, variable_ref};
use super::Recognizer;
use crate::script::{Comparison, Condition, Operand, Phase, Subject, VariableTarget};

const HEADER_PRESENCE_CALL: &str = "pm.response.headers.has";
const VARIABLE_PRESENCE_CALLS: [(&str, VariableTarget); 3] = [
    ("pm.variables.has", VariableTarget::Request),
    ("pm.environment.has", VariableTarget::Environment),
    ("pm.collectionVariables.has", VariableTarget::Collection),
];
const EMPTY_CALL: &str = "_.isEmpty";
const INCLUDES: &str = "includes";
const UNDEFINED: &str = "undefined";

impl Recognizer {
    pub(super) fn condition(&self, expression: &Expr) -> Option<Condition> {
        expressible(normalized(self.raw_condition(expression)?))
    }

    fn raw_condition(&self, expression: &Expr) -> Option<Condition> {
        match expression {
            Expr::Group(inner) => self.raw_condition(inner),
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
        if !matches!(inner, Expr::Group(_)) {
            if let Some(condition) = self.call_condition(inner) {
                return Some(normalize::negated(condition));
            }
        }
        Some(Condition::Not(Box::new(self.raw_condition(inner)?)))
    }

    fn binary(&self, operator: &str, left: &Expr, right: &Expr) -> Option<Condition> {
        let subject = self.subject(left)?;
        if right.path().as_deref() == Some(UNDEFINED) {
            let comparison = match operator {
                "===" | "==" => Comparison::NotExists,
                "!==" | "!=" => Comparison::Exists,
                _ => return None,
            };
            return Some(compare(subject, comparison, None));
        }
        if let (Subject::Variable(_), Some(value)) = (&subject, literal(right)) {
            if value.is_null() && !is_strict(operator) {
                return missing_variable(subject, operator);
            }
            if self.phase == Phase::BeforeRequest && is_strict(operator) && !value.is_string() {
                return None;
            }
        }
        let comparison = match operator {
            "===" | "==" => Comparison::Is,
            "!==" | "!=" => Comparison::IsNot,
            ">" => Comparison::Above,
            "<" => Comparison::Below,
            _ => return None,
        };
        let operand = self.operand_for(&subject, right)?;
        Some(compare(subject, comparison, Some(operand)))
    }

    fn call_condition(&self, expression: &Expr) -> Option<Condition> {
        if let Some((object, [needle])) = expression.method_call(INCLUDES) {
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
            subject @ Subject::Json(_) => Some(compare(subject, Comparison::Exists, None)),
            _ => None,
        }
    }
}

fn missing_variable(subject: Subject, operator: &str) -> Option<Condition> {
    let comparison = match operator {
        "==" => Comparison::NotExists,
        "!=" => Comparison::Exists,
        _ => return None,
    };
    Some(compare(subject, comparison, None))
}

fn is_strict(operator: &str) -> bool {
    matches!(operator, "===" | "!==")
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
