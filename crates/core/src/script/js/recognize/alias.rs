use std::collections::HashMap;

use serde_json::Value;

use crate::script::{Condition, Statement, Subject};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Alias {
    Subject(Subject),
    Literal(Value),
    Condition(Condition),
}

#[derive(Debug, Clone, Default)]
pub(super) struct Aliases {
    known: HashMap<String, Alias>,
}

impl Aliases {
    pub(super) fn remember(&mut self, name: &str, alias: Alias) {
        self.known.insert(name.to_string(), alias);
    }

    pub(super) fn subject(&self, name: &str) -> Option<&Subject> {
        match self.known.get(name)? {
            Alias::Subject(subject) => Some(subject),
            _ => None,
        }
    }

    pub(super) fn literal(&self, name: &str) -> Option<&Value> {
        match self.known.get(name)? {
            Alias::Literal(value) => Some(value),
            _ => None,
        }
    }

    pub(super) fn condition(&self, name: &str) -> Option<&Condition> {
        match self.known.get(name)? {
            Alias::Condition(condition) => Some(condition),
            _ => None,
        }
    }

    pub(super) fn forget_changed(&mut self, statement: &Statement) {
        let changed = match statement {
            Statement::Set { variable, .. }
            | Statement::Clear { variable, .. }
            | Statement::Save { variable, .. } => variable,
            _ => return,
        };
        self.known.retain(|_, alias| match alias {
            Alias::Subject(Subject::Variable(read)) => read.name != *changed,
            Alias::Condition(_) => false,
            _ => true,
        });
    }

    pub(super) fn leave_block(&mut self, mut outer: Aliases) {
        outer
            .known
            .retain(|name, alias| self.known.get(name) == Some(alias));
        *self = outer;
    }
}
