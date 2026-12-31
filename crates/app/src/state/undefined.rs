use requestor_core::prepared::PreparedRequest;
use requestor_core::workspace::{VariableAssignment, VariableHome};

use super::overlay::Overlay;
use super::tab::TabId;
use super::AppState;

const UNUSABLE_VARIABLES: &str = "Not filled in, the value refers to itself or is too long:";
const NAME_SEPARATOR: &str = ", ";

impl AppState {
    pub(super) fn remember_undefined(&mut self, id: TabId, request: &PreparedRequest) {
        let scope = self.variable_scope(id);
        let (unusable, undefined): (Vec<_>, Vec<_>) = request
            .unresolved_variables()
            .into_iter()
            .partition(|name| scope.lookup(name).is_some());
        if !unusable.is_empty() {
            self.warn(format!(
                "{UNUSABLE_VARIABLES} {}",
                unusable.join(NAME_SEPARATOR)
            ));
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.undefined_when_sent = undefined;
        }
    }

    pub fn undefined_variables(&self, id: TabId) -> Vec<String> {
        let Some(tab) = self
            .tab(id)
            .filter(|tab| !tab.undefined_when_sent.is_empty())
        else {
            return Vec::new();
        };
        let scope = self.variable_scope(id);
        tab.undefined_when_sent
            .iter()
            .filter(|name| scope.lookup(name).is_none())
            .cloned()
            .collect()
    }

    pub(super) fn define_variables(&mut self, id: TabId) {
        let names = self.undefined_variables(id);
        let Some(first) = names.first() else {
            return;
        };
        if self.variable_homes(id).home_of(first).is_none() {
            self.new_environment();
        }
        let Some(home) = self.variable_homes(id).home_of(first).cloned() else {
            return;
        };
        for name in names {
            self.assign_variable(&VariableAssignment {
                home: home.clone(),
                name,
                value: String::new(),
            });
        }
        self.overlay = Some(match home {
            VariableHome::Environment { id, .. } => {
                Overlay::EnvironmentEditor { environment_id: id }
            }
            VariableHome::Collection { id, .. }
            | VariableHome::Folder {
                collection_id: id, ..
            } => Overlay::CollectionEditor { collection_id: id },
        });
    }
}
