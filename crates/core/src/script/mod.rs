mod chain;
mod complete;
mod dynamic;
mod js;
mod kind;
mod literal;
mod parse;
mod path;
mod print;
mod report;
mod run;
mod stored;
mod variable_ref;

use serde_json::Value;

pub use chain::{BeforeRun, HeldScript, ScriptChain, ScriptOwner, UnconvertedGuards, Verdict};
pub use complete::Completion;
pub use dynamic::Dynamic;
pub use js::{Unconverted, UnconvertedLine};
pub use kind::JsonKind;
pub use parse::ScriptError;
pub use path::JsonPath;
pub use report::{CheckOutcome, ScriptReport, VariableWrite, Written};
pub use run::ScriptContext;
pub use stored::{RequestScripts, StoredScript};
pub use variable_ref::VariableRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    BeforeRequest,
    AfterResponse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VariableTarget {
    #[default]
    Environment,
    Collection,
    Request,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Status,
    Time,
    Body,
    Header(String),
    Json(JsonPath),
    Count(JsonPath),
    Variable(VariableRef),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    Literal(Value),
    Variable(VariableRef),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Is,
    IsNot,
    Contains,
    NotContains,
    Above,
    Below,
    AtLeast,
    AtMost,
    IsKind(JsonKind),
    IsNotKind(JsonKind),
    IsTruthy,
    IsNotTruthy,
    Exists,
    NotExists,
    IsEmpty,
    IsNotEmpty,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    Compare {
        subject: Subject,
        comparison: Comparison,
        operand: Option<Operand>,
    },
    Not(Box<Condition>),
    All(Vec<Condition>),
    Any(Vec<Condition>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SetValue {
    Literal(Value),
    Dynamic(Dynamic),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Blank,
    Comment(String),
    Set {
        variable: String,
        value: SetValue,
        target: VariableTarget,
    },
    Clear {
        variable: String,
        target: VariableTarget,
    },
    Expect {
        condition: Condition,
        name: Option<String>,
    },
    Save {
        subject: Subject,
        variable: String,
        target: VariableTarget,
    },
    Fail(String),
    Skip,
    If(Conditional),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub condition: Condition,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conditional {
    pub branches: Vec<Branch>,
    pub otherwise: Option<Vec<Statement>>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Script {
    pub statements: Vec<Statement>,
}

impl Script {
    pub fn is_empty(&self) -> bool {
        self.statements
            .iter()
            .all(|statement| matches!(statement, Statement::Blank))
    }
}

impl Statement {
    pub(crate) fn can_stop(&self) -> bool {
        match self {
            Statement::Fail(_) | Statement::Skip => true,
            Statement::If(conditional) => conditional.can_stop(),
            _ => false,
        }
    }
}

impl Condition {
    pub(crate) fn any_comparison(
        &self,
        test: &impl Fn(&Subject, Option<&Operand>) -> bool,
    ) -> bool {
        match self {
            Condition::Compare {
                subject, operand, ..
            } => test(subject, operand.as_ref()),
            Condition::Not(inner) => inner.any_comparison(test),
            Condition::All(parts) | Condition::Any(parts) => {
                parts.iter().any(|part| part.any_comparison(test))
            }
        }
    }
}

impl Conditional {
    fn can_stop(&self) -> bool {
        self.branches
            .iter()
            .flat_map(|branch| &branch.body)
            .chain(self.otherwise.iter().flatten())
            .any(Statement::can_stop)
    }
}

impl Script {
    fn can_stop(&self) -> bool {
        self.statements.iter().any(Statement::can_stop)
    }
}

impl VariableTarget {
    pub fn persists(self) -> bool {
        self != VariableTarget::Request
    }
}

impl Subject {
    pub fn is_variable(&self) -> bool {
        matches!(self, Subject::Variable(_))
    }

    pub fn needs_response(&self) -> bool {
        !matches!(self, Subject::Variable(_))
    }
}

impl Comparison {
    pub fn takes_operand(self) -> bool {
        !matches!(
            self,
            Comparison::Exists
                | Comparison::NotExists
                | Comparison::IsEmpty
                | Comparison::IsNotEmpty
                | Comparison::IsKind(_)
                | Comparison::IsNotKind(_)
                | Comparison::IsTruthy
                | Comparison::IsNotTruthy
        )
    }
}
