mod condition;

use super::super::literal::quote;
use crate::script::dynamic::MILLIS_PER_SECOND;
use crate::script::path::LENGTH;
use crate::script::{Conditional, Dynamic, Operand, Script, SetValue, Statement, Subject};

const INDENT: &str = "    ";
const GET: &str = "get";
const HAS: &str = "has";
pub(super) const SKIP_CALL: &str = "pm.execution.skipRequest";

impl Script {
    pub fn javascript_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        write_block(&self.statements, 0, &mut lines);
        lines
    }
}

fn write_block(statements: &[Statement], depth: usize, lines: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::Blank => lines.push(String::new()),
            Statement::If(conditional) => write_conditional(conditional, depth, lines),
            other => lines.push(format!("{}{}", INDENT.repeat(depth), other.javascript())),
        }
    }
}

fn write_conditional(conditional: &Conditional, depth: usize, lines: &mut Vec<String>) {
    let indent = INDENT.repeat(depth);
    for (index, branch) in conditional.branches.iter().enumerate() {
        let opening = if index == 0 {
            format!("{indent}if")
        } else {
            format!("{indent}}} else if")
        };
        lines.push(format!("{opening} ({}) {{", branch.condition.javascript()));
        write_block(&branch.body, depth + 1, lines);
    }
    if let Some(otherwise) = &conditional.otherwise {
        lines.push(format!("{indent}}} else {{"));
        write_block(otherwise, depth + 1, lines);
    }
    lines.push(format!("{indent}}}"));
}

impl Statement {
    fn javascript(&self) -> String {
        match self {
            Statement::Blank | Statement::If(_) => String::new(),
            Statement::Comment(text) => format!("// {text}"),
            Statement::Set {
                variable,
                value,
                target,
            } => {
                format!(
                    "{}.set({}, {});",
                    target.javascript(),
                    quote(variable),
                    value.javascript()
                )
            }
            Statement::Clear { variable, target } => {
                format!("{}.unset({});", target.javascript(), quote(variable))
            }
            Statement::Save {
                subject,
                variable,
                target,
            } => {
                format!(
                    "{}.set({}, {});",
                    target.javascript(),
                    quote(variable),
                    subject.javascript()
                )
            }
            Statement::Expect { condition, name } => {
                let title = name.clone().unwrap_or_else(|| condition.title());
                format!(
                    "pm.test({}, () => {});",
                    quote(&title),
                    condition.assertion()
                )
            }
            Statement::Fail(message) => format!("throw new Error({});", quote(message)),
            Statement::Skip => format!("{SKIP_CALL}();"),
        }
    }
}

impl SetValue {
    fn javascript(&self) -> String {
        match self {
            SetValue::Literal(value) => value.to_string(),
            SetValue::Dynamic(dynamic) => dynamic.javascript(),
        }
    }
}

impl Dynamic {
    fn javascript(self) -> String {
        match self {
            Dynamic::Uuid => "pm.variables.replaceIn(\"{{$guid}}\")".to_string(),
            Dynamic::Timestamp => format!("Math.floor(Date.now() / {MILLIS_PER_SECOND})"),
            Dynamic::TimestampMillis => "Date.now()".to_string(),
            Dynamic::RandomNumber { min, max } => format!("_.random({min}, {max})"),
            Dynamic::NowIso => "new Date().toISOString()".to_string(),
        }
    }
}

impl Subject {
    fn javascript(&self) -> String {
        match self {
            Subject::Status => "pm.response.code".to_string(),
            Subject::Time => "pm.response.responseTime".to_string(),
            Subject::Body => "pm.response.text()".to_string(),
            Subject::Header(name) => format!("pm.response.headers.get({})", quote(name)),
            Subject::Json(path) => format!("pm.response.json(){}", path.accessor()),
            Subject::Count(path) => {
                format!("pm.response.json(){}.{LENGTH}", path.accessor())
            }
            Subject::Variable(variable) => variable.javascript(GET),
        }
    }

    fn presence(&self) -> Option<String> {
        match self {
            Subject::Header(name) => Some(format!("pm.response.headers.has({})", quote(name))),
            Subject::Variable(variable) => Some(variable.javascript(HAS)),
            _ => None,
        }
    }
}

impl Operand {
    fn javascript(&self) -> String {
        match self {
            Operand::Literal(value) => value.to_string(),
            Operand::Variable(variable) => variable.javascript(GET),
        }
    }
}
