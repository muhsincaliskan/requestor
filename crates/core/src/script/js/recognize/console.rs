use super::super::syntax::Expr;
use crate::script::Statement;

const CONSOLE: &str = "console.";
const QUIET_CALLS: [&str; 5] = ["json", "text", "get", "stringify", "toObject"];

pub(super) fn log_note(expression: &Expr) -> Option<Statement> {
    let Expr::Call(callee, arguments) = expression else {
        return None;
    };
    let path = callee.path().filter(|path| path.starts_with(CONSOLE))?;
    if !arguments.iter().all(is_quiet) {
        return None;
    }
    let shown = match arguments.as_slice() {
        [Expr::Text(text)] => crate::script::literal::quote(text),
        _ => "…".to_string(),
    };
    Some(Statement::Comment(
        format!("{path}({shown})").replace('\n', " "),
    ))
}

fn is_quiet(expression: &Expr) -> bool {
    match expression {
        Expr::Text(_) | Expr::Number(_) | Expr::Name(_) => true,
        Expr::Member(inner, _) | Expr::Not(inner) | Expr::Negate(inner) | Expr::Group(inner) => {
            is_quiet(inner)
        }
        Expr::Index(left, right) | Expr::Binary(_, left, right) => {
            is_quiet(left) && is_quiet(right)
        }
        Expr::List(items) => items.iter().all(is_quiet),
        Expr::Call(callee, arguments) => is_quiet_call(callee) && arguments.iter().all(is_quiet),
        Expr::New(_) | Expr::Function(_) => false,
    }
}

fn is_quiet_call(callee: &Expr) -> bool {
    callee
        .path()
        .as_deref()
        .and_then(|path| path.rsplit('.').next())
        .is_some_and(|name| QUIET_CALLS.contains(&name))
}
