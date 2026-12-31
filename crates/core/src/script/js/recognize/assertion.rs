use super::super::syntax::{Body, Expr, JsStatement, Located};
use super::condition::compare;
use super::normalize::{self, expressible, normalized};
use super::Recognizer;
use crate::script::{Comparison, Condition, Subject};

const EXPECT_CALL: &str = "pm.expect";
const STATUS_ASSERTION: &str = "pm.response.to.have.status";
const HEADER_ASSERTION: &str = "pm.response.to.have.header";
const NO_HEADER_ASSERTION: &str = "pm.response.to.not.have.header";
const NOT: &str = "not";
const FILLER_WORDS: [&str; 7] = ["to", "be", "have", "a", "an", "deep", "that"];

impl Recognizer {
    pub(super) fn test_condition(&self, body: &Body) -> Option<Condition> {
        let assertions: Vec<&Expr> = match body {
            Body::Expression(expression) => vec![expression],
            Body::Block(statements) => assertion_statements(statements)?,
        };
        let mut conditions = assertions
            .into_iter()
            .map(|assertion| self.assertion(assertion))
            .collect::<Option<Vec<_>>>()?;
        match conditions.len() {
            0 => None,
            1 => conditions.pop(),
            _ => expressible(normalized(Condition::All(conditions))),
        }
    }

    fn assertion(&self, expression: &Expr) -> Option<Condition> {
        if let Some([code]) = expression.call_of(STATUS_ASSERTION) {
            return Some(compare(
                Subject::Status,
                Comparison::Is,
                Some(self.operand_for(&Subject::Status, code)?),
            ));
        }
        for (call, comparison) in [
            (HEADER_ASSERTION, Comparison::Exists),
            (NO_HEADER_ASSERTION, Comparison::NotExists),
        ] {
            if let Some([Expr::Text(name)]) = expression.call_of(call) {
                return Some(compare(Subject::Header(name.clone()), comparison, None));
            }
        }
        let (value, words, argument) = chai_chain(expression)?;
        self.chai(value, &words, argument)
    }

    fn chai(&self, value: &Expr, words: &[String], argument: Option<&Expr>) -> Option<Condition> {
        let negated = words.iter().filter(|word| *word == NOT).count() % 2 == 1;
        let meaningful: Vec<&str> = words
            .iter()
            .map(String::as_str)
            .filter(|word| *word != NOT && !FILLER_WORDS.contains(word))
            .collect();
        let [word] = meaningful.as_slice() else {
            return None;
        };
        if *word == "true" || *word == "false" {
            let condition = self.condition(value)?;
            let flipped = negated != (*word == "false");
            return Some(if flipped {
                Condition::Not(Box::new(condition))
            } else {
                condition
            });
        }
        let (comparison, needs_argument) = chai_word(word)?;
        let subject = self.subject(value)?;
        let operand = match (needs_argument, argument) {
            (true, Some(argument)) => Some(self.operand_for(&subject, argument)?),
            (false, None) => None,
            _ => return None,
        };
        let condition = compare(subject, comparison, operand);
        Some(if negated {
            normalize::negated(condition)
        } else {
            condition
        })
    }
}

fn chai_word(word: &str) -> Option<(Comparison, bool)> {
    Some(match word {
        "eql" | "equal" | "equals" | "eq" => (Comparison::Is, true),
        "include" | "includes" | "contain" | "contains" => (Comparison::Contains, true),
        "above" | "greaterThan" | "gt" => (Comparison::Above, true),
        "below" | "lessThan" | "lt" => (Comparison::Below, true),
        "undefined" => (Comparison::NotExists, false),
        "exist" => (Comparison::Exists, false),
        "empty" => (Comparison::IsEmpty, false),
        _ => return None,
    })
}

fn chai_chain(expression: &Expr) -> Option<(&Expr, Vec<String>, Option<&Expr>)> {
    let (mut current, argument) = match expression {
        Expr::Call(callee, arguments) if arguments.len() <= 1 => {
            (callee.as_ref(), arguments.first())
        }
        other => (other, None),
    };
    let mut words = Vec::new();
    loop {
        match current {
            Expr::Member(object, word) => {
                words.push(word.clone());
                current = object;
            }
            Expr::Call(_, _) => {
                let [value] = current.call_of(EXPECT_CALL)? else {
                    return None;
                };
                words.reverse();
                return Some((value, words, argument));
            }
            _ => return None,
        }
    }
}

fn assertion_statements(statements: &[Located]) -> Option<Vec<&Expr>> {
    statements
        .iter()
        .filter(|located| {
            !matches!(
                located.statement,
                JsStatement::Blank | JsStatement::Comment(_)
            )
        })
        .map(|located| match &located.statement {
            JsStatement::Expression(expression) => Some(expression),
            _ => None,
        })
        .collect()
}
