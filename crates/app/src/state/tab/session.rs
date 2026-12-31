use requestor_core::collection::Item;
use requestor_core::draft::{RequestDraft, ScriptsDraft};
use requestor_core::settings::RequestOverrides;
use requestor_core::workspace::{SessionTab, Workspace};

use super::{ItemBinding, RequestTab, TabId};

const RESTORED_AT: f64 = 0.0;

impl RequestTab {
    pub fn from_session(id: TabId, saved: &SessionTab, workspace: &Workspace) -> Self {
        let binding = saved
            .collection_id
            .as_deref()
            .zip(saved.item_id.as_deref())
            .filter(|(collection, item)| {
                workspace
                    .collection(collection)
                    .is_some_and(|found| found.find_item(item).is_some())
            })
            .map(|(collection, item)| ItemBinding::new(collection, item));
        let stored_item = binding.as_ref().and_then(|binding| {
            workspace
                .collection(&binding.collection_id)?
                .find_item(&binding.item_id)
        });
        let stored = stored_item.and_then(Item::full_request);
        let saved_scripts =
            ScriptsDraft::from_events(stored_item.and_then(|item| item.event.as_ref()));
        let saved_overrides = stored_item
            .map(|item| RequestOverrides::from_extra(&item.extra))
            .unwrap_or_default();
        let unsaved = saved.unsaved_request.is_some() || stored.is_none();
        let mut draft = match saved.unsaved_request.as_ref().or(stored.as_ref()) {
            Some(request) => RequestDraft::from_request(saved.name.as_str(), request),
            None => RequestDraft::blank(saved.name.as_str()),
        }
        .with_saved_scripts(saved_scripts)
        .with_saved_overrides(saved_overrides);
        if let Some(text) = &saved.unsaved_before_script {
            draft.scripts.before.text.clone_from(text);
        }
        if let Some(text) = saved.unsaved_after_text() {
            draft.scripts.after.text = text;
        }
        if let Some(overrides) = saved.unsaved_overrides() {
            draft.overrides = overrides;
        }
        let mut tab = RequestTab::with_draft(id, binding, draft, unsaved);
        tab.edited_at = unsaved.then_some(RESTORED_AT);
        if tab.binding.is_none() {
            tab.source = saved
                .source()
                .map(|(collection, item)| ItemBinding::new(collection, item));
        }
        tab
    }

    pub fn to_session(&self) -> SessionTab {
        SessionTab {
            collection_id: self
                .binding
                .as_ref()
                .map(|bound| bound.collection_id.clone()),
            item_id: self.binding.as_ref().map(|bound| bound.item_id.clone()),
            name: self.draft.name.clone(),
            unsaved_request: self.unsaved.then(|| self.draft.to_request()),
            unsaved_before_script: self
                .unsaved
                .then(|| self.draft.scripts.before.session_text())
                .flatten(),
            unsaved_after_script: self
                .unsaved
                .then(|| self.draft.scripts.after.session_text())
                .flatten(),
            source_collection_id: self.source.as_ref().map(|from| from.collection_id.clone()),
            source_item_id: self.source.as_ref().map(|from| from.item_id.clone()),
            ..SessionTab::default()
        }
        .with_unsaved_overrides(self.unsaved.then_some(&self.draft.overrides))
    }
}
