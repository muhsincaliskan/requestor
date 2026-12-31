mod alias;
mod chai;
mod chai_words;
mod condition;
mod console;
mod failure;
mod normalize;
mod response_chai;
mod testing;
mod value;
mod variable_change;

use super::export::SKIP_CALL;
use super::syntax::{Expr, JsStatement, Located};
use crate::script::{Branch, Conditional, JsonPath, Operand, Phase, Statement, Subject};
use alias::{Alias, Aliases};
use console::log_note;
use failure::fail_message;

const UNKNOWN: &str = "not a pattern Requestor can convert";

pub(super) type Failures = Vec<(usize, String)>;

pub(super) struct Recognizer {
    phase: Phase,
    aliases: Aliases,
    test_title: Option<String>,
}

impl Recognizer {
    pub(super) fn new(phase: Phase) -> Self {
        Recognizer {
            phase,
            aliases: Aliases::default(),
            test_title: None,
        }
    }

    pub(super) fn statements(&mut self, program: &[Located]) -> Result<Vec<Statement>, Failures> {
        let mut statements = Vec::new();
        let mut failures = Vec::new();
        for located in program {
            match self.located(located) {
                Ok(found) => statements.extend(found),
                Err(mut inner) => failures.append(&mut inner),
            }
        }
        if failures.is_empty() {
            Ok(statements)
        } else {
            Err(failures)
        }
    }

    pub(super) fn located(&mut self, located: &Located) -> Result<Vec<Statement>, Failures> {
        let found = self
            .statement(&located.statement)
            .map_err(|inner| match inner.is_empty() {
                true => vec![(located.first_line, UNKNOWN.to_string())],
                false => inner,
            })?;
        for statement in &found {
            self.aliases.forget_changed(statement);
        }
        Ok(found)
    }

    fn block(&mut self, program: &[Located]) -> Result<Vec<Statement>, Failures> {
        let outer = self.aliases.clone();
        let found = match self.test_title.clone() {
            Some(title) => self.test_block(&title, program),
            None => self.statements(program),
        };
        self.aliases.leave_block(outer);
        found
    }

    fn statement(&mut self, statement: &JsStatement) -> Result<Vec<Statement>, Failures> {
        match statement {
            JsStatement::Blank => Ok(vec![Statement::Blank]),
            JsStatement::Comment(text) => Ok(vec![Statement::Comment(text.clone())]),
            JsStatement::Declare { name, value } => self.declare(name, value),
            JsStatement::Unpack { fields, value } => self.unpack(fields, value),
            JsStatement::Throw(error) => one(fail_message(error)),
            JsStatement::If {
                condition,
                then,
                otherwise,
            } => self
                .conditional(condition, then, otherwise.as_deref())
                .map(|found| vec![found]),
            JsStatement::Expression(expression) => self.expression(expression),
        }
    }

    fn declare(&mut self, name: &str, value: &Expr) -> Result<Vec<Statement>, Failures> {
        let alias = self
            .subject(value)
            .map(Alias::Subject)
            .or_else(|| self.literal(value).map(Alias::Literal))
            .or_else(|| self.condition(value).map(Alias::Condition))
            .ok_or_else(Vec::new)?;
        self.aliases.remember(name, alias);
        Ok(Vec::new())
    }

    fn unpack(
        &mut self,
        fields: &[(String, String)],
        value: &Expr,
    ) -> Result<Vec<Statement>, Failures> {
        let path: JsonPath = self.json_path(value).ok_or_else(Vec::new)?;
        for (key, name) in fields {
            let field = Alias::Subject(Subject::Json(path.with_key(key)));
            self.aliases.remember(name, field);
        }
        Ok(Vec::new())
    }

    fn conditional(
        &mut self,
        condition: &Expr,
        then: &[Located],
        otherwise: Option<&[Located]>,
    ) -> Result<Statement, Failures> {
        let condition = self.condition(condition).ok_or_else(Vec::new)?;
        let branches = vec![Branch {
            condition,
            body: self.block(then)?,
        }];
        let otherwise = otherwise.map(|body| self.block(body)).transpose()?;
        let found = Conditional {
            branches,
            otherwise,
        }
        .flattened();
        if found.skips_on_a_flag_variable() {
            return Err(Vec::new());
        }
        Ok(Statement::If(found))
    }

    fn expression(&mut self, expression: &Expr) -> Result<Vec<Statement>, Failures> {
        if matches!(expression, Expr::Text(_)) {
            return Ok(Vec::new());
        }
        if let Some(found) = self.test_call(expression) {
            return found;
        }
        if let Some(checks) = self.bare_assertion(expression) {
            return Ok(checks);
        }
        one(self.simple_statement(expression))
    }

    fn simple_statement(&self, expression: &Expr) -> Option<Statement> {
        self.variable_change(expression)
            .or_else(|| fail_message(expression))
            .or_else(|| self.skip(expression))
            .or_else(|| log_note(expression))
            .or_else(|| self.legacy_test(expression))
    }

    fn skip(&self, expression: &Expr) -> Option<Statement> {
        let is_skip =
            self.phase == Phase::BeforeRequest && expression.call_of(SKIP_CALL) == Some(&[]);
        is_skip.then_some(Statement::Skip)
    }
}

impl Conditional {
    fn skips_on_a_flag_variable(&self) -> bool {
        let compares_flag = |subject: &Subject, operand: Option<&Operand>| {
            subject.is_variable()
                && matches!(operand, Some(Operand::Literal(value)) if value.is_boolean())
        };
        self.skips()
            && self
                .branches
                .iter()
                .any(|branch| branch.condition.any_comparison(&compares_flag))
    }

    fn skips(&self) -> bool {
        self.branches
            .iter()
            .flat_map(|branch| &branch.body)
            .chain(self.otherwise.iter().flatten())
            .any(|statement| match statement {
                Statement::Skip => true,
                Statement::If(nested) => nested.skips(),
                _ => false,
            })
    }

    fn flattened(mut self) -> Self {
        if let Some([Statement::If(_)]) = self.otherwise.as_deref() {
            if let Some(Statement::If(nested)) = self.otherwise.take().and_then(|mut one| one.pop())
            {
                self.branches.extend(nested.branches);
                self.otherwise = nested.otherwise;
            }
        }
        self
    }
}

fn one(statement: Option<Statement>) -> Result<Vec<Statement>, Failures> {
    statement
        .map(|statement| vec![statement])
        .ok_or_else(Vec::new)
}
