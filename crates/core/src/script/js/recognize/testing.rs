use super::super::syntax::{Body, Expr, JsStatement, Located};
use super::failure::test_failure;
use super::normalize::{expressible, normalized};
use super::{Failures, Recognizer, UNKNOWN};
use crate::script::{Branch, Condition, Conditional, Phase, Statement};

const TEST_CALL: &str = "pm.test";
const LEGACY_TESTS: &str = "tests";
const ASSIGN: &str = "=";

impl Recognizer {
    pub(super) fn test_call(
        &mut self,
        expression: &Expr,
    ) -> Option<Result<Vec<Statement>, Failures>> {
        let [Expr::Text(title), Expr::Function(body)] = expression.call_of(TEST_CALL)? else {
            return None;
        };
        if let Some(failure) = test_failure(body) {
            return Some(Ok(vec![failure]));
        }
        let outer = self.aliases.clone();
        self.test_title = Some(title.clone());
        let found = match body {
            Body::Block(statements) => self.test_block(title, statements),
            Body::Expression(assertion) => self
                .assertion(assertion)
                .map(|conditions| checks(title, conditions))
                .ok_or_else(Vec::new),
        };
        self.test_title = None;
        self.aliases.leave_block(outer);
        Some(found)
    }

    pub(super) fn test_block(
        &mut self,
        title: &str,
        program: &[Located],
    ) -> Result<Vec<Statement>, Failures> {
        let mut block = TestBlock::default();
        let mut failures = Vec::new();
        for located in program {
            if let Err(mut inner) = self.test_step(located, title, &mut block) {
                failures.append(&mut inner);
            }
        }
        block.flush(title);
        if failures.is_empty() && !block.found.is_empty() {
            return Ok(block.found);
        }
        Err(failures)
    }

    fn test_step(
        &mut self,
        located: &Located,
        title: &str,
        block: &mut TestBlock,
    ) -> Result<(), Failures> {
        if let JsStatement::Expression(expression) = &located.statement {
            if let Some(conditions) = self.assertion(expression) {
                block.pending.extend(conditions);
                return Ok(());
            }
        }
        let effects: Vec<Statement> = self
            .located(located)?
            .into_iter()
            .filter(|statement| !matches!(statement, Statement::Blank | Statement::Comment(_)))
            .collect();
        if effects.iter().any(Statement::can_stop) {
            return Err(vec![(located.first_line, UNKNOWN.to_string())]);
        }
        if block.has_nested_checks && !effects.is_empty() {
            return Err(vec![(located.first_line, UNKNOWN.to_string())]);
        }
        block.has_nested_checks = effects.iter().any(Statement::checks);
        block.add_effects(title, effects);
        Ok(())
    }

    pub(super) fn bare_assertion(&self, expression: &Expr) -> Option<Vec<Statement>> {
        if self.phase == Phase::BeforeRequest {
            return None;
        }
        let required = self.assertion(expression)?;
        Some(required.into_iter().map(Statement::require).collect())
    }

    pub(super) fn legacy_test(&self, expression: &Expr) -> Option<Statement> {
        let Expr::Binary(ASSIGN, target, value) = expression else {
            return None;
        };
        let Expr::Index(object, name) = target.as_ref() else {
            return None;
        };
        if object.path().as_deref() != Some(LEGACY_TESTS) {
            return None;
        }
        Some(Statement::Expect {
            condition: self.condition(value)?,
            name: Some(name.text()?.to_string()),
        })
    }
}

#[derive(Default)]
struct TestBlock {
    passed: Vec<Condition>,
    pending: Vec<Condition>,
    found: Vec<Statement>,
    has_nested_checks: bool,
}

impl TestBlock {
    fn flush(&mut self, title: &str) {
        let pending = std::mem::take(&mut self.pending);
        self.passed.extend(pending.iter().cloned());
        self.found.extend(checks(title, pending));
    }

    fn add_effects(&mut self, title: &str, effects: Vec<Statement>) {
        if effects.is_empty() {
            return;
        }
        self.flush(title);
        let guarded = self.passed.iter().rev().fold(effects, |body, condition| {
            vec![Statement::when(condition.clone(), body, None)]
        });
        self.found.extend(guarded);
    }
}

impl Statement {
    fn checks(&self) -> bool {
        match self {
            Statement::Expect { .. } => true,
            Statement::If(conditional) => conditional
                .branches
                .iter()
                .flat_map(|branch| &branch.body)
                .chain(conditional.otherwise.iter().flatten())
                .any(Statement::checks),
            _ => false,
        }
    }

    fn when(
        condition: Condition,
        body: Vec<Statement>,
        otherwise: Option<Vec<Statement>>,
    ) -> Statement {
        Statement::If(Conditional {
            branches: vec![Branch { condition, body }],
            otherwise,
        })
    }

    fn require(condition: Condition) -> Statement {
        let failure = Statement::Fail(condition.title());
        Statement::when(condition, Vec::new(), Some(vec![failure]))
    }

    fn check(title: &str, condition: Condition) -> Statement {
        let name = (condition.title() != title).then(|| title.to_string());
        Statement::Expect { condition, name }
    }
}

fn checks(title: &str, mut conditions: Vec<Condition>) -> Vec<Statement> {
    if conditions.len() == 1 {
        return conditions
            .pop()
            .map(|condition| Statement::check(title, condition))
            .into_iter()
            .collect();
    }
    match expressible(normalized(Condition::All(conditions.clone()))) {
        Some(together) if !conditions.is_empty() => vec![Statement::check(title, together)],
        _ => conditions
            .into_iter()
            .map(|condition| Statement::check(title, condition))
            .collect(),
    }
}
