use requestor_core::collection::Collection;
use requestor_core::environment::Environment;
use requestor_core::workspace::{Fingerprint, Workspace};

use super::migration_form::counted;
use super::overlay::LibraryTarget;

pub const COLLECTION_NOUN: &str = "collection";
pub const ENVIRONMENT_NOUN: &str = "environment";
const UNDO_REMOVES_COPY: &str = "Undo removes the one just added.";

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedEntry {
    pub target: LibraryTarget,
    pub name: String,
    pub size: usize,
    same_name_count: usize,
    repeated: bool,
    fingerprint: Option<Fingerprint>,
}

impl ImportedEntry {
    pub fn collection(workspace: &Workspace, id: String, known: usize) -> Self {
        let collections = &workspace.collections;
        let added = workspace.collection(&id);
        let name = added.map_or_else(String::new, |added| added.info.name.trim().to_string());
        let has_name = |other: &&Collection| other.info.name.trim() == name;
        ImportedEntry {
            size: added.map_or(0, Collection::request_count),
            same_name_count: collections.iter().filter(has_name).count(),
            repeated: collections.iter().take(known).any(|other| has_name(&other)),
            fingerprint: workspace.collection_fingerprint(&id),
            target: LibraryTarget::Collection { collection_id: id },
            name,
        }
    }

    pub fn environment(workspace: &Workspace, id: String, known: usize) -> Self {
        let environments = &workspace.environments;
        let added = workspace.environment(&id);
        let name = added.map_or_else(String::new, |added| added.name.trim().to_string());
        let has_name = |other: &&Environment| other.name.trim() == name;
        ImportedEntry {
            size: added.map_or(0, |added| added.values.len()),
            same_name_count: environments.iter().filter(has_name).count(),
            repeated: environments
                .iter()
                .take(known)
                .any(|other| has_name(&other)),
            fingerprint: workspace.environment_fingerprint(&id),
            target: LibraryTarget::Environment { environment_id: id },
            name,
        }
    }

    pub fn is_changed_in(&self, workspace: &Workspace) -> bool {
        let current = match &self.target {
            LibraryTarget::Environment { environment_id } => {
                workspace.environment_fingerprint(environment_id)
            }
            LibraryTarget::Collection { collection_id }
            | LibraryTarget::Item { collection_id, .. } => {
                workspace.collection_fingerprint(collection_id)
            }
        };
        current.is_some() && current != self.fingerprint
    }

    pub fn is_collection(&self) -> bool {
        matches!(self.target, LibraryTarget::Collection { .. })
    }

    pub fn is_repeated(&self) -> bool {
        self.repeated
    }

    pub fn title(&self) -> String {
        if self.is_repeated() {
            format!("{} was already here", self.name)
        } else {
            format!("Imported {}", self.name)
        }
    }

    pub fn detail(&self) -> String {
        let (noun, contents) = if self.is_collection() {
            (COLLECTION_NOUN, counted(self.size, "request"))
        } else {
            (ENVIRONMENT_NOUN, counted(self.size, "variable"))
        };
        if self.is_repeated() {
            let copies = counted(self.same_name_count, noun);
            format!("You now have {copies} with this name. {UNDO_REMOVES_COPY}")
        } else {
            format!("Added to your {noun}s with {contents}.")
        }
    }
}
