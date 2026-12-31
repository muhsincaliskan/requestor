use serde_json::Value;

use super::compare::text_of;
use super::Runner;
use crate::response::HttpResponse;
use crate::script::path::LENGTH;
use crate::script::{Subject, VariableRef, VariableTarget};

const NO_RESPONSE: &str = "there is no response yet";
const NOT_JSON: &str = "body is not JSON";
const MISSING_HEADER: &str = "header is missing";
const MISSING_VALUE: &str = "no value at this path";
const MISSING_VARIABLE: &str = "variable is not defined";

impl Runner<'_, '_> {
    pub(super) fn observe(&mut self, subject: &Subject) -> Result<Option<Value>, String> {
        if let Subject::Variable(variable) = subject {
            return Ok(self.variable(variable).map(Value::String));
        }
        let response = self.context.response.ok_or(NO_RESPONSE)?;
        Ok(match subject {
            Subject::Status => Some(Value::from(response.status)),
            Subject::Time => Some(Value::from(elapsed_millis(response))),
            Subject::Body => Some(Value::String(response.body_text().into_owned())),
            Subject::Header(name) => response
                .header(name)
                .map(|value| Value::String(value.to_string())),
            Subject::Json(path) => path.find(self.json(response)?).cloned(),
            Subject::Count(path) => path.find(self.json(response)?).and_then(count_of),
            Subject::Variable(_) => None,
        })
    }

    pub(super) fn variable(&self, variable: &VariableRef) -> Option<String> {
        let scope = self.context.variables;
        let name = &variable.name;
        let (written, stored) = match variable.within {
            Some(target) => (
                self.written_in.get(&(name.clone(), target)),
                self.stored_within(target, name),
            ),
            None => (self.written.get(name), scope.lookup(name)),
        };
        match written {
            Some(written) => written.clone(),
            None => stored.map(|raw| scope.resolve(raw).text),
        }
    }

    fn stored_within(&self, target: VariableTarget, name: &str) -> Option<&str> {
        let scope = self.context.variables;
        let borrows_collection =
            target == VariableTarget::Environment && !scope.has_environment() && !self.guarding;
        if borrows_collection {
            scope.lookup(name)
        } else {
            scope.lookup_within(target, name)
        }
    }

    fn json(&mut self, response: &HttpResponse) -> Result<&Value, String> {
        let parsed = self.json.get_or_insert_with(|| {
            serde_json::from_slice(&response.body).map_err(|_| NOT_JSON.to_string())
        });
        parsed.as_ref().map_err(Clone::clone)
    }
}

fn count_of(value: &Value) -> Option<Value> {
    match value {
        Value::Array(items) => Some(Value::from(items.len())),
        Value::String(text) => Some(Value::from(text.encode_utf16().count())),
        Value::Object(fields) => fields.get(LENGTH).cloned(),
        _ => None,
    }
}

fn elapsed_millis(response: &HttpResponse) -> u64 {
    u64::try_from(response.elapsed.as_millis()).unwrap_or(u64::MAX)
}

impl Subject {
    pub(super) fn missing_reason(&self) -> &'static str {
        match self {
            Subject::Header(_) => MISSING_HEADER,
            Subject::Variable(_) => MISSING_VARIABLE,
            _ => MISSING_VALUE,
        }
    }

    pub(super) fn shown(&self, value: &Value) -> String {
        match self {
            Subject::Json(_) => value.to_string(),
            _ => text_of(value),
        }
    }
}
