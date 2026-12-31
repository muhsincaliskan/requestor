use requestor_core::collection::Item;
use requestor_core::response::HttpResponse;
use requestor_core::script::{
    BeforeRun, RequestScripts, Script, ScriptChain, ScriptContext, ScriptOwner, ScriptReport,
    StoredScript, UnconvertedGuards,
};
use requestor_core::workspace::ChangedStores;

use super::tab::{RequestTab, TabId};
use super::AppState;

impl AppState {
    pub(super) fn script_chain(&self, id: TabId) -> ScriptChain {
        let Some(tab) = self.tab(id) else {
            return ScriptChain::default();
        };
        let scope = tab.scope();
        let original = scope.and_then(|scope| {
            self.workspace
                .collection(&scope.collection_id)?
                .find_item(&scope.item_id)
        });
        self.workspace
            .inherited_scripts(
                scope.map(|scope| scope.collection_id.as_str()),
                scope.map(|scope| scope.item_id.as_str()),
            )
            .with(ScriptOwner::Request, tab.sent_scripts(original))
    }

    pub(super) fn run_before_scripts(&mut self, id: TabId, guards: UnconvertedGuards) -> BeforeRun {
        let collection_id = self
            .tab(id)
            .and_then(RequestTab::scope)
            .map(|scope| scope.collection_id.clone());
        self.script_chain(id).run_before(guards, |script, locals| {
            let report = self.run_script(id, script, locals, None);
            self.store_extracted(&report, collection_id.as_deref());
            report
        })
    }

    pub(super) fn run_after_scripts(
        &mut self,
        id: TabId,
        chain: &ScriptChain,
        before: Option<ScriptReport>,
        response: &HttpResponse,
        collection_id: Option<&str>,
    ) -> Option<ScriptReport> {
        let mut ran = false;
        let report = chain.run_after(before.unwrap_or_default(), |script, locals| {
            ran = true;
            let report = self.run_script(id, script, locals, Some(response));
            self.store_extracted(&report, collection_id);
            report
        });
        (ran || !report.is_empty()).then_some(report)
    }

    fn run_script(
        &self,
        id: TabId,
        script: &Script,
        locals: &[(String, String)],
        response: Option<&HttpResponse>,
    ) -> ScriptReport {
        let scope = self
            .sendable(id)
            .map(|(_, scope)| scope.with_request_variables(locals))
            .unwrap_or_default();
        script.run(&ScriptContext {
            response,
            variables: &scope,
        })
    }

    fn store_extracted(&mut self, report: &ScriptReport, collection_id: Option<&str>) {
        let changed = self.workspace.store_extracted(report, collection_id);
        self.mark_extraction_changes(changed);
    }

    pub(super) fn mark_extraction_changes(&mut self, changed: ChangedStores) {
        if let Some(environment_id) = changed.environment_id {
            self.unsaved.touch_environment(&environment_id, self.now);
        }
        if let Some(collection_id) = changed.collection_id {
            self.unsaved.touch_collection(&collection_id, self.now);
        }
    }
}

impl RequestTab {
    fn sent_scripts(&self, original: Option<&Item>) -> RequestScripts {
        let own = self.draft.scripts.effective();
        let is_reopened_copy = self.binding.is_none()
            && !self.draft.scripts.before.is_edited()
            && own.before == StoredScript::default();
        match original.filter(|_| is_reopened_copy) {
            Some(item) => RequestScripts {
                before: item.stored_scripts().before,
                ..own
            },
            None => own,
        }
    }
}
