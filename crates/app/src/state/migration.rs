use std::path::PathBuf;

use requestor_core::migration::{MigrationReport, PostmanExportFiles, WorkspaceArchive};

use super::overlay::Overlay;
use super::{Action, AppState, Effect};

pub(super) const ALREADY_RUNNING: &str = "An import is already running";
const MORE_FILES: &str = "more files yet";
const EXPORTED_TO: &str = "Saving the workspace zip to";
const EXPORT_FAILED: &str = "Could not export the workspace:";

impl AppState {
    pub(super) fn dispatch_migration_action(&mut self, action: Action, effects: &mut Vec<Effect>) {
        match action {
            Action::FilesDropped(paths) => self.import_dropped(paths, effects),
            Action::ImportFiles(paths) => self.import_files(paths, effects),
            Action::ChooseImportFiles => effects.push(Effect::PickImportFiles),
            Action::ChooseWorkspaceArchiveLocation => {
                effects.push(Effect::PickWorkspaceArchiveLocation)
            }
            Action::ExportWorkspaceArchive(path) => self.export_workspace_archive(path, effects),
            Action::MigrationFinished { job, report } => self.finish_migration(job, *report),
            other => self.dispatch_postman_action(other, effects),
        }
    }

    fn import_dropped(&mut self, mut paths: Vec<PathBuf>, effects: &mut Vec<Effect>) {
        if paths.len() == 1 && !paths[0].is_dir() && !PostmanExportFiles::is_archive(&paths[0]) {
            self.dispatch_transfer_action(Action::ImportFile(paths.remove(0)), effects);
        } else if !paths.is_empty() {
            self.import_files(paths, effects);
        }
    }

    pub(super) fn import_files(&mut self, paths: Vec<PathBuf>, effects: &mut Vec<Effect>) {
        if self.migration.is_working() {
            self.import_failed(MORE_FILES, ALREADY_RUNNING.to_string());
            return;
        }
        self.next_job += 1;
        let job = self.next_job;
        if let Some(Overlay::Import(form)) = &mut self.overlay {
            form.start_reading(job);
            self.migration.start_preview(job);
        } else {
            self.migration.start(job);
            self.overlay.get_or_insert(Overlay::PostmanMigration);
        }
        effects.push(Effect::ImportFiles { job, paths });
    }

    fn export_workspace_archive(&mut self, path: PathBuf, effects: &mut Vec<Effect>) {
        match WorkspaceArchive::of(&self.workspace, self.migration.include_credentials) {
            Ok(contents) => {
                self.inform(format!("{EXPORTED_TO} {}", path.display()));
                effects.push(Effect::WriteArchive { path, contents });
            }
            Err(error) => self.report_error(format!("{EXPORT_FAILED} {error}")),
        }
    }

    fn finish_migration(&mut self, job: u64, report: MigrationReport) {
        if self.migration.finish_preview(job) {
            self.offer_to_waiting_form(job, report);
            return;
        }
        self.migration.finish(job, &report);
        self.postman.progress = None;
        self.receive(report);
    }
}
