use super::super::syntax::Expr;
use super::chai_words::{comparison_word, word_claim};
use super::condition::{compare, compare_with, is_boolean};
use super::normalize::{expressible, negated_parts, normalized};
use super::Recognizer;
use crate::script::{Comparison, Condition, JsonKind, Subject};

const EXPECT_CALL: &str = "pm.expect";
const RESPONSE: &str = "pm.response";
const NOT: &str = "not";
const FILLER_WORDS: [&str; 14] = [
    "to", "be", "been", "have", "has", "is", "a", "an", "at", "and", "that", "which", "with",
    "deep",
];

const MEASURED_WORDS: [&str; 3] = ["property", "lengthOf", "length"];

pub(super) struct Link<'a> {
    pub(super) word: &'a str,
    pub(super) arguments: Option<&'a [Expr]>,
}

struct Claim<'a> {
    value: &'a Expr,
    subject: Option<Subject>,
}

impl Recognizer {
    pub(super) fn assertion(&self, expression: &Expr) -> Option<Vec<Condition>> {
        let (root, links) = chain(expression)?;
        let mut claim = match root.call_of(EXPECT_CALL) {
            Some([value] | [value, _]) => Some(Claim {
                value,
                subject: self.subject(value),
            }),
            Some(_) => return None,
            None => None,
        };
        let mut is_negated = false;
        let mut found = Vec::new();
        for link in &links {
            if link.word == NOT {
                is_negated = true;
            } else if !link.is_filler() {
                let holder = claim.as_ref().and_then(|claim| claim.holder(link));
                let conditions = match &mut claim {
                    Some(claim) => self.claim(claim, link)?,
                    None => self.response_claim(link)?,
                };
                if is_negated {
                    found.extend(holder);
                }
                found.extend(applied(conditions, is_negated)?);
            }
        }
        (!found.is_empty()).then_some(found)
    }

    fn claim(&self, claim: &mut Claim, link: &Link) -> Option<Vec<Condition>> {
        if let Expr::List(items) = claim.value {
            return self.listed(items, link);
        }
        if let ("true" | "false", None, None) = (link.word, link.arguments, &claim.subject) {
            let condition = is_boolean(claim.value)
                .then(|| self.condition(claim.value))
                .flatten()?;
            return match link.word {
                "true" => Some(vec![condition]),
                _ => expressible(normalized(Condition::Not(Box::new(condition))))
                    .map(|condition| vec![condition]),
            };
        }
        let subject = claim.subject.clone()?;
        match link.arguments {
            None => word_claim(subject, link.word),
            Some(arguments) if link.word == "property" => self.property(claim, arguments),
            Some(arguments) => self.call_claim(subject, link.word, arguments),
        }
    }

    fn listed(&self, items: &[Expr], link: &Link) -> Option<Vec<Condition>> {
        match (link.word, link.arguments?) {
            ("include" | "contain" | "includes" | "contains", [value]) => {
                self.one_of(self.subject(value)?, items)
            }
            _ => None,
        }
    }

    pub(super) fn one_of(&self, subject: Subject, items: &[Expr]) -> Option<Vec<Condition>> {
        let has_untyped = items.iter().any(|item| item.text().is_none());
        if subject.is_variable() && has_untyped {
            return None;
        }
        let choices = items
            .iter()
            .map(|item| {
                let operand = self.operand_for(&subject, item)?;
                Some(compare_with(subject.clone(), Comparison::Is, operand))
            })
            .collect::<Option<Vec<_>>>()?;
        (!choices.is_empty()).then(|| vec![any(choices)])
    }

    fn property(&self, claim: &mut Claim, arguments: &[Expr]) -> Option<Vec<Condition>> {
        let Some(Subject::Json(path)) = &claim.subject else {
            return None;
        };
        let (Expr::Text(key), value) = (arguments.first()?, arguments.get(1)) else {
            return None;
        };
        let property = Subject::Json(path.with_key(key).writable()?);
        claim.subject = Some(property.clone());
        Some(vec![match value {
            Some(value) => {
                let operand = self.operand_for(&property, value)?;
                compare_with(property, Comparison::Is, operand)
            }
            None => compare(property, Comparison::Exists, None),
        }])
    }

    fn call_claim(
        &self,
        subject: Subject,
        word: &str,
        arguments: &[Expr],
    ) -> Option<Vec<Condition>> {
        match (word, arguments) {
            ("a" | "an", [Expr::Text(name), ..]) => {
                let kind = JsonKind::from_chai_name(name).filter(|_| !subject.is_variable())?;
                Some(vec![compare(subject, Comparison::IsKind(kind), None)])
            }
            ("oneOf", [Expr::List(items), ..]) => self.one_of(subject, items),
            ("within", [low, high]) => Some(vec![
                self.compared(subject.clone(), Comparison::AtLeast, low)?,
                self.compared(subject, Comparison::AtMost, high)?,
            ]),
            ("lengthOf" | "length", [size, ..]) => {
                let Subject::Json(path) = subject else {
                    return None;
                };
                self.compared(Subject::Count(path), Comparison::Is, size)
                    .map(|condition| vec![condition])
            }
            (_, [operand] | [operand, Expr::Text(_)]) => self
                .compared(subject, comparison_word(word)?, operand)
                .map(|condition| vec![condition]),
            _ => None,
        }
    }

    fn compared(
        &self,
        subject: Subject,
        comparison: Comparison,
        operand: &Expr,
    ) -> Option<Condition> {
        let operand = self.operand_for(&subject, operand)?;
        Some(compare_with(subject, comparison, operand))
    }
}

impl Claim<'_> {
    fn holder(&self, link: &Link) -> Option<Condition> {
        let path = match self.subject.as_ref()? {
            Subject::Count(path) => path,
            Subject::Json(path) if MEASURED_WORDS.contains(&link.word) => path,
            _ => return None,
        };
        (!path.is_root()).then(|| compare(Subject::Json(path.clone()), Comparison::Exists, None))
    }
}

impl Link<'_> {
    fn is_filler(&self) -> bool {
        self.arguments.is_none() && FILLER_WORDS.contains(&self.word)
    }
}

fn any(mut choices: Vec<Condition>) -> Condition {
    match choices.len() {
        1 => choices.remove(0),
        _ => Condition::Any(choices),
    }
}

fn applied(mut conditions: Vec<Condition>, is_negated: bool) -> Option<Vec<Condition>> {
    if is_negated {
        let only = conditions.pop().filter(|_| conditions.is_empty())?;
        conditions = vec![negated_parts(only)];
    }
    Some(
        conditions
            .into_iter()
            .flat_map(|condition| match condition {
                Condition::All(parts) => parts,
                other => vec![other],
            })
            .collect(),
    )
}

fn chain(expression: &Expr) -> Option<(&Expr, Vec<Link<'_>>)> {
    let mut links = Vec::new();
    let mut current = expression;
    loop {
        let (member, arguments) = match current {
            Expr::Call(callee, arguments) => (callee.as_ref(), Some(arguments.as_slice())),
            other => (other, None),
        };
        let is_root =
            current.call_of(EXPECT_CALL).is_some() || current.path().as_deref() == Some(RESPONSE);
        if is_root {
            links.reverse();
            return Some((current, links));
        }
        let Expr::Member(object, word) = member else {
            return None;
        };
        links.push(Link { word, arguments });
        current = object;
    }
}
