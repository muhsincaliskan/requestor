use crate::script::js::TEXT_CALL;
use crate::script::literal::quote;
use crate::script::{Comparison, Condition, Operand, Subject};

const NULL: &str = "null";

impl Condition {
    pub(super) fn javascript(&self) -> String {
        match self {
            Condition::Compare {
                subject,
                comparison,
                operand,
            } => expression(
                subject,
                *comparison,
                operand.as_ref().map(Operand::javascript),
            ),
            Condition::Not(inner) => format!("!({})", inner.javascript()),
            Condition::All(parts) => joined(parts, " && "),
            Condition::Any(parts) => joined(parts, " || "),
        }
    }

    pub(super) fn assertion(&self) -> String {
        match self {
            Condition::Compare {
                subject,
                comparison,
                operand,
            } => chai(
                subject,
                *comparison,
                operand.as_ref().map(Operand::javascript),
            ),
            other => format!("pm.expect({}).to.be.true", other.javascript()),
        }
    }
}

fn joined(parts: &[Condition], separator: &str) -> String {
    parts
        .iter()
        .map(|part| match part {
            Condition::All(_) | Condition::Any(_) => format!("({})", part.javascript()),
            other => other.javascript(),
        })
        .collect::<Vec<_>>()
        .join(separator)
}

fn expression(subject: &Subject, comparison: Comparison, operand: Option<String>) -> String {
    let value = subject.javascript();
    let operand = operand.unwrap_or_default();
    let is_flag = matches!(operand.as_str(), "true" | "false");
    match (comparison, subject.presence()) {
        (Comparison::Is, _) if subject.is_variable() && is_flag => {
            format!("{TEXT_CALL}({value}) == {}", quote(&operand))
        }
        (Comparison::IsNot, _) if subject.is_variable() && is_flag => {
            format!("{TEXT_CALL}({value}) != {}", quote(&operand))
        }
        (Comparison::IsTruthy, _) if subject.is_variable() => format!("!_.isEmpty({value})"),
        (Comparison::IsNotTruthy, _) if subject.is_variable() => format!("_.isEmpty({value})"),
        (Comparison::Exists, Some(presence)) => presence,
        (Comparison::NotExists, Some(presence)) => format!("!{presence}"),
        (Comparison::Exists, None) => format!("{value} !== undefined"),
        (Comparison::NotExists, None) => format!("{value} === undefined"),
        (Comparison::Is, _) if operand == NULL => format!("{value} === {operand}"),
        (Comparison::IsNot, _) if operand == NULL => format!("{value} !== {operand}"),
        (Comparison::Is, _) => format!("{value} == {operand}"),
        (Comparison::IsNot, _) => format!("{value} != {operand}"),
        (Comparison::Contains, _) => format!("{value}.includes({operand})"),
        (Comparison::NotContains, _) => format!("!{value}.includes({operand})"),
        (Comparison::Above, _) => format!("{value} > {operand}"),
        (Comparison::Below, _) => format!("{value} < {operand}"),
        (Comparison::AtLeast, _) => format!("{value} >= {operand}"),
        (Comparison::AtMost, _) => format!("{value} <= {operand}"),
        (Comparison::IsKind(kind), _) => format!("{}({value})", kind.test_call()),
        (Comparison::IsNotKind(kind), _) => format!("!{}({value})", kind.test_call()),
        (Comparison::IsTruthy, _) => format!("!!{value}"),
        (Comparison::IsNotTruthy, _) => format!("!{value}"),
        (Comparison::IsEmpty, _) => format!("_.isEmpty({value})"),
        (Comparison::IsNotEmpty, _) => format!("!_.isEmpty({value})"),
    }
}

fn chai(subject: &Subject, comparison: Comparison, operand: Option<String>) -> String {
    let operand = operand.unwrap_or_default();
    match (subject, comparison) {
        (Subject::Status, Comparison::Is) if operand.parse::<u16>().is_ok() => {
            format!("pm.response.to.have.status({operand})")
        }
        (Subject::Header(name), Comparison::Exists) => {
            format!("pm.response.to.have.header({})", quote(name))
        }
        (Subject::Header(name), Comparison::NotExists) => {
            format!("pm.response.to.not.have.header({})", quote(name))
        }
        _ => format!(
            "pm.expect({}).to.{}",
            subject.javascript(),
            chain(comparison, &operand)
        ),
    }
}

fn chain(comparison: Comparison, operand: &str) -> String {
    match comparison {
        Comparison::Is => format!("eql({operand})"),
        Comparison::IsNot => format!("not.eql({operand})"),
        Comparison::Contains => format!("include({operand})"),
        Comparison::NotContains => format!("not.include({operand})"),
        Comparison::Above => format!("be.above({operand})"),
        Comparison::Below => format!("be.below({operand})"),
        Comparison::AtLeast => format!("be.at.least({operand})"),
        Comparison::AtMost => format!("be.at.most({operand})"),
        Comparison::IsKind(kind) => format!("be.a({})", quote(kind.chai_name())),
        Comparison::IsNotKind(kind) => format!("not.be.a({})", quote(kind.chai_name())),
        Comparison::IsTruthy => "be.ok".to_string(),
        Comparison::IsNotTruthy => "not.be.ok".to_string(),
        Comparison::Exists => "not.be.undefined".to_string(),
        Comparison::NotExists => "be.undefined".to_string(),
        Comparison::IsEmpty => "be.empty".to_string(),
        Comparison::IsNotEmpty => "not.be.empty".to_string(),
    }
}
