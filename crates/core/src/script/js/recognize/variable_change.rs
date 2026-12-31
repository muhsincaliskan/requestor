use super::super::syntax::Expr;
use super::value::dynamic;
use super::Recognizer;
use crate::script::{SetValue, Statement, VariableTarget};

const SETTERS: [(&str, VariableTarget); 4] = [
    ("pm.environment.set", VariableTarget::Environment),
    (
        "postman.setEnvironmentVariable",
        VariableTarget::Environment,
    ),
    ("pm.collectionVariables.set", VariableTarget::Collection),
    ("pm.variables.set", VariableTarget::Request),
];
const UNSETTERS: [(&str, VariableTarget); 4] = [
    ("pm.environment.unset", VariableTarget::Environment),
    (
        "postman.clearEnvironmentVariable",
        VariableTarget::Environment,
    ),
    ("pm.collectionVariables.unset", VariableTarget::Collection),
    ("pm.variables.unset", VariableTarget::Request),
];

impl Recognizer {
    pub(super) fn variable_change(&self, expression: &Expr) -> Option<Statement> {
        if let Some((target, [name, value])) = find_call(expression, &SETTERS) {
            return self.assignment(name.text()?, value, target);
        }
        let (target, [name]) = find_call(expression, &UNSETTERS)? else {
            return None;
        };
        Some(Statement::Clear {
            variable: name.text()?.to_string(),
            target,
        })
    }

    fn assignment(
        &self,
        variable: &str,
        value: &Expr,
        target: VariableTarget,
    ) -> Option<Statement> {
        let variable = variable.to_string();
        if let Some(subject) = self.subject(value) {
            return Some(Statement::Save {
                subject,
                variable,
                target,
            });
        }
        let value = match self.literal(value) {
            Some(literal) => SetValue::Literal(literal),
            None => SetValue::Dynamic(dynamic(value)?),
        };
        Some(Statement::Set {
            variable,
            value,
            target,
        })
    }
}

fn find_call<'a>(
    expression: &'a Expr,
    calls: &[(&str, VariableTarget)],
) -> Option<(VariableTarget, &'a [Expr])> {
    calls.iter().find_map(|(path, target)| {
        expression
            .call_of(path)
            .map(|arguments| (*target, arguments))
    })
}
