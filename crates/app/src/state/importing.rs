use requestor_core::collection::Collection;
use requestor_core::environment::Environment;
use requestor_core::import::ImportedRequest;
use requestor_core::migration::MigrationReport;

use super::import_receipt::{ImportReceipt, ImportToast};
use super::import_review::ImportReview;
use super::imported_entry::ImportedEntry;
use super::overlay::Overlay;
use super::tab::RequestTab;
use super::{AppState, Effect};

const IMPORT_UNDONE: &str = "Import undone";
const KEPT_BECAUSE_CHANGED: &str = "was kept because it changed after the import";

impl AppState {
    pub(super) fn offer(&mut self, report: MigrationReport) {
        let workspace = &self.workspace;
        match &mut self.overlay {
            Some(Overlay::Import(form))
                if report.imported_count() == 0 && report.failures.len() < 2 =>
            {
                form.reject(ImportReceipt::from_failures(report).summary())
            }
            Some(Overlay::Import(form)) => form.offer(ImportReview::new(report, workspace)),
            _ => self.receive(report),
        }
    }

    pub(super) fn offer_to_waiting_form(&mut self, job: u64, report: MigrationReport) {
        let waiting = match &mut self.overlay {
            Some(Overlay::Import(form)) => form.finish_reading(job),
            _ => false,
        };
        if waiting {
            self.offer(report);
        }
    }

    pub(super) fn confirm_import(&mut self) {
        let review = match &mut self.overlay {
            Some(Overlay::Import(form)) => form.review.take(),
            _ => None,
        };
        if let Some(review) = review {
            self.overlay = None;
            self.receive(review.report);
        }
    }

    pub(super) fn receive(&mut self, report: MigrationReport) {
        let mut receipt = ImportReceipt {
            failures: report.failures,
            warnings: report.warnings,
            ..ImportReceipt::default()
        };
        let known_collections = self.workspace.collections.len();
        for collection in report.collections {
            let entry = self.receive_collection(collection, known_collections);
            receipt.added.push(entry);
        }
        let known_environments = self.workspace.environments.len();
        for environment in report.environments {
            let entry = self.receive_environment(environment, known_environments);
            receipt.added.push(entry);
        }
        for request in report.requests {
            receipt.opened.push(self.receive_request(request));
        }
        self.show_receipt(receipt);
    }

    pub(super) fn receive_collection(
        &mut self,
        collection: Collection,
        known: usize,
    ) -> ImportedEntry {
        let id = self.workspace.add_collection(collection);
        self.unsaved.touch_collection(&id, self.now);
        ImportedEntry::collection(&self.workspace, id, known)
    }

    fn receive_environment(&mut self, environment: Environment, known: usize) -> ImportedEntry {
        let id = self.workspace.add_environment(environment);
        self.unsaved.touch_environment(&id, self.now);
        ImportedEntry::environment(&self.workspace, id, known)
    }

    fn receive_request(&mut self, imported: ImportedRequest) -> String {
        let id = self.allocate_tab_id();
        self.open_tab(RequestTab::for_request(
            id,
            &imported.name,
            &imported.request,
        ));
        imported.name
    }

    pub(super) fn show_receipt(&mut self, receipt: ImportReceipt) {
        self.import_toast = Some(ImportToast::new(receipt, self.now));
    }

    pub(super) fn close_import_dialog(&mut self) {
        if matches!(self.overlay, Some(Overlay::Import(_))) {
            self.overlay = None;
        }
    }

    pub(super) fn import_failed(&mut self, source: &str, reason: String) {
        match &mut self.overlay {
            Some(Overlay::Import(form)) => {
                form.reject(ImportReceipt::failed(source, reason).summary())
            }
            _ => self.show_receipt(ImportReceipt::failed(source, reason)),
        }
    }

    pub(super) fn undo_import(&mut self, effects: &mut Vec<Effect>) {
        let Some(toast) = self.import_toast.take() else {
            return;
        };
        let (changed, untouched): (Vec<_>, Vec<_>) = toast
            .receipt
            .added
            .iter()
            .partition(|entry| entry.is_changed_in(&self.workspace));
        for entry in untouched {
            self.remove(&entry.target, effects);
        }
        self.migration.outcome = None;
        match changed.first() {
            Some(entry) => self.warn(format!("{} {KEPT_BECAUSE_CHANGED}", entry.name)),
            None => self.inform(IMPORT_UNDONE),
        }
    }
}
