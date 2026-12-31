use super::literal::quote;
use super::VariableTarget;

const PLACE_WORD: &str = "in";
const ANY_SCOPE: &str = "pm.variables";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableRef {
    pub name: String,
    pub within: Option<VariableTarget>,
}

impl VariableRef {
    pub fn anywhere(name: impl Into<String>) -> Self {
        VariableRef {
            name: name.into(),
            within: None,
        }
    }

    pub fn within(name: impl Into<String>, target: VariableTarget) -> Self {
        VariableRef {
            name: name.into(),
            within: target.persists().then_some(target),
        }
    }

    pub fn text(&self) -> String {
        let placeholder = format!("{{{{{}}}}}", self.name);
        match self.within {
            Some(target) => format!("{placeholder} {PLACE_WORD} {}", target.word()),
            None => placeholder,
        }
    }

    pub(super) fn javascript(&self, method: &str) -> String {
        let scope = self.within.map_or(ANY_SCOPE, VariableTarget::javascript);
        format!("{scope}.{method}({})", quote(&self.name))
    }
}

impl VariableTarget {
    pub(super) fn javascript(self) -> &'static str {
        match self {
            VariableTarget::Environment => "pm.environment",
            VariableTarget::Collection => "pm.collectionVariables",
            VariableTarget::Request => "pm.variables",
        }
    }
}
