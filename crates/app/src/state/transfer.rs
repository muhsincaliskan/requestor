use std::path::{Path, PathBuf};

use requestor_core::collection::Collection;
use requestor_core::environment::Environment;
use requestor_core::import::wsdl::is_wsdl_address;
use requestor_core::import::{
    import_file_text, import_text, ImportError, Imported, MAX_IMPORT_FILE_BYTES,
};
use requestor_core::migration::MigrationReport;

use super::export_format::ExportFormat;
use super::overlay::{ImportForm, LibraryTarget, Overlay};
use super::{Action, AppState, Effect};

const PASTED_TEXT: &str = "the pasted text";
const ADDRESS: &str = "from the address";
const FILE_TOO_LARGE: &str = "the file is too large";
const FILE_UNREADABLE: &str = "the file could not be read:";

impl AppState {
    pub(super) fn dispatch_transfer_action(&mut self, action: Action, effects: &mut Vec<Effect>) {
        match action {
            Action::ImportText(text) if is_wsdl_address(&text) => {
                self.download_import(text, effects)
            }
            Action::ImportText(text) => self.import(PASTED_TEXT, import_text(&text)),
            Action::ImportDownloaded { job, imported } => self.finish_download(job, *imported),
            Action::ImportFile(path) => self.import_file(&path),
            Action::Export {
                target,
                file_path,
                keep_credentials,
            } => self.export(&target, file_path, keep_credentials, effects),
            Action::ChooseImportFile => effects.push(Effect::PickImportFile),
            Action::ChooseExportLocation {
                target,
                suggested,
                keep_credentials,
            } => effects.push(Effect::PickExportLocation {
                target,
                suggested,
                keep_credentials,
            }),
            other => self.dispatch_migration_action(other, effects),
        }
    }

    fn import_file(&mut self, path: &Path) {
        let source = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let too_large =
            std::fs::metadata(path).is_ok_and(|file| file.len() > MAX_IMPORT_FILE_BYTES);
        if too_large {
            self.import_failed(&source, FILE_TOO_LARGE.to_string());
            return;
        }
        match std::fs::read_to_string(path) {
            Ok(text) => self.import(&source, import_file_text(&text, path)),
            Err(error) => self.import_failed(&source, format!("{FILE_UNREADABLE} {error}")),
        }
    }

    fn import(&mut self, source: &str, imported: Result<Imported, ImportError>) {
        if let Err(error) = &imported {
            self.import_failed(source, error.to_string());
            return;
        }
        let mut report = MigrationReport::default();
        report.record(source, imported);
        self.receive(report);
        self.close_import_dialog();
    }

    fn download_import(&mut self, address: String, effects: &mut Vec<Effect>) {
        self.next_job += 1;
        let job = self.next_job;
        if !matches!(self.overlay, Some(Overlay::Import(_))) {
            self.overlay = Some(Overlay::Import(ImportForm::with_text(address.clone())));
        }
        if let Some(Overlay::Import(form)) = &mut self.overlay {
            form.start_download(job);
        }
        effects.push(Effect::DownloadImport {
            job,
            address: address.trim().to_string(),
            settings: Box::new(self.workspace.settings.request.clone()),
        });
    }

    fn finish_download(&mut self, job: u64, imported: Result<Imported, ImportError>) {
        let current = match &mut self.overlay {
            Some(Overlay::Import(form)) => form.finish_download(job),
            _ => false,
        };
        if current {
            self.import(ADDRESS, imported);
        }
    }

    pub fn exposed_credential_count(&self, target: &LibraryTarget) -> usize {
        match target {
            LibraryTarget::Collection { collection_id } => self
                .workspace
                .collection(collection_id)
                .map_or(0, Collection::literal_secret_count),
            LibraryTarget::Item {
                collection_id,
                item_id,
            } => self
                .workspace
                .collection(collection_id)
                .and_then(|collection| collection.find_item(item_id))
                .map_or(0, |item| {
                    Collection::containing(item.clone()).literal_secret_count()
                }),
            LibraryTarget::Environment { environment_id } => self
                .workspace
                .environment(environment_id)
                .map_or(0, Environment::unmarked_secret_count),
        }
    }

    fn export(
        &mut self,
        target: &LibraryTarget,
        file_path: PathBuf,
        keep_credentials: bool,
        effects: &mut Vec<Effect>,
    ) {
        let format = ExportFormat::of(&file_path);
        let settings = &self.workspace.settings.request;
        let document = match target {
            LibraryTarget::Collection { collection_id } => self
                .workspace
                .collection(collection_id)
                .map(|collection| format.render(&collection.shared(keep_credentials), settings)),
            LibraryTarget::Item {
                collection_id,
                item_id,
            } => self
                .workspace
                .collection(collection_id)
                .and_then(|collection| collection.find_item(item_id))
                .map(|item| {
                    format.render(
                        &Collection::containing(item.clone()).shared(keep_credentials),
                        settings,
                    )
                }),
            LibraryTarget::Environment { environment_id } => self
                .workspace
                .environment(environment_id)
                .map(|environment| environment.shared(keep_credentials).to_export_json()),
        };
        match document {
            Some(Ok(contents)) => {
                effects.push(Effect::WriteFile {
                    path: file_path,
                    contents,
                });
                self.overlay = None;
            }
            Some(Err(error)) => self.report_error(format!("Could not export: {error}")),
            None => self.report_error("Nothing to export"),
        }
    }
}
