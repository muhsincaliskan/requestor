use requestor_core::collection::Collection;
use requestor_core::environment::Environment;
use requestor_core::import::ImportedRequest;
use requestor_core::migration::MigrationReport;

use super::import_receipt::{ImportReceipt, ImportToast, ImportedEntry};
use super::overlay::{LibraryTarget, Overlay};
use super::tab::RequestTab;
use super::{AppState, Effect};

const IMPORT_UNDONE: &str = "Import undone";

impl AppState {
    pub(super) fn receive(&mut self, report: MigrationReport) {
        let mut receipt = ImportReceipt {
            failures: report.failures,
            warnings: report.warnings,
            ..ImportReceipt::default()
        };
        for collection in report.collections {
            receipt.added.push(self.receive_collection(collection));
        }
        for environment in report.environments {
            receipt.added.push(self.receive_environment(environment));
        }
        for request in report.requests {
            receipt.opened.push(self.receive_request(request));
        }
        self.show_receipt(receipt);
    }

    pub(super) fn receive_collection(&mut self, collection: Collection) -> ImportedEntry {
        let name = collection.info.name.clone();
        let size = collection.request_count();
        let collection_id = self.workspace.add_collection(collection);
        self.unsaved.touch_collection(&collection_id, self.now);
        ImportedEntry {
            same_name_count: self.workspace.collections_named(&name),
            target: LibraryTarget::Collection { collection_id },
            name,
            size,
        }
    }

    fn receive_environment(&mut self, environment: Environment) -> ImportedEntry {
        let name = environment.name.clone();
        let size = environment.values.len();
        let environment_id = self.workspace.add_environment(environment);
        self.unsaved.touch_environment(&environment_id, self.now);
        ImportedEntry {
            same_name_count: self.workspace.environments_named(&name),
            target: LibraryTarget::Environment { environment_id },
            name,
            size,
        }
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
                form.error = Some(format!("Could not import {source}: {reason}"))
            }
            _ => self.show_receipt(ImportReceipt::failed(source, reason)),
        }
    }

    pub(super) fn undo_import(&mut self, effects: &mut Vec<Effect>) {
        let Some(toast) = self.import_toast.take() else {
            return;
        };
        for entry in &toast.receipt.added {
            self.remove(&entry.target, effects);
        }
        self.inform(IMPORT_UNDONE);
    }
}
