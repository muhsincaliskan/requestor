use super::super::syntax::{Body, Expr, JsStatement, Located};
use crate::script::Statement;

pub(super) fn fail_message(expression: &Expr) -> Option<Statement> {
    let message = match expression {
        Expr::New(call) => match call.call_of("Error")? {
            [message] => message.text()?,
            _ => return None,
        },
        other => match other.call_of("pm.expect.fail")? {
            [message] => message.text()?,
            _ => return None,
        },
    };
    Some(Statement::Fail(message.to_string()))
}

pub(super) fn test_failure(body: &Body) -> Option<Statement> {
    match body {
        Body::Expression(expression) => fail_message(expression),
        Body::Block(statements) => match statements.as_slice() {
            [Located {
                statement: JsStatement::Expression(expression),
                ..
            }] => fail_message(expression),
            _ => None,
        },
    }
}
