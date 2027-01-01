use std::path::{Path, PathBuf};

use requestor_core::workspace::{StoreError, StoreWrite};

use super::import_receipt::ImportReceipt;
use super::overlay::LibraryTarget;
use super::{Action, AppState, Effect};

const SAVING_IN_TEXT: &str = "Saving";
const SAVE_TO_FOLDER_FAILED: &str = "Could not save to the folder:";
const SAVE_FAILED: &str = "Could not save";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderPurpose {
    SaveCollection(String),
    OpenCollection,
    DataFolder,
    PostmanExport,
}

impl AppState {
    pub(super) fn dispatch_folder_action(&mut self, action: Action, effects: &mut Vec<Effect>) {
        match action {
            Action::ChooseFolder(purpose) => effects.push(Effect::PickFolder(purpose)),
            Action::FolderPicked { purpose, path } => match purpose {
                FolderPurpose::SaveCollection(collection_id) => {
                    self.save_collection_to(&collection_id, path, effects)
                }
                FolderPurpose::OpenCollection => self.open_collection_folder(path, effects),
                FolderPurpose::DataFolder => self.move_data_folder(path),
                FolderPurpose::PostmanExport => self.import_files(vec![path], effects),
            },
            Action::ResetDataFolder => self.reset_data_folder(),
            Action::StopSavingToFolder(collection_id) => {
                self.stop_saving_to_folder(&collection_id, effects)
            }
            other => self.dispatch_run_action(other, effects),
        }
    }

    pub fn linked_folder(&self, collection_id: &str) -> Option<&Path> {
        self.store.linked_folder(collection_id)
    }

    fn save_collection_to(
        &mut self,
        collection_id: &str,
        root: PathBuf,
        effects: &mut Vec<Effect>,
    ) {
        let Some(collection) = self.workspace.collection(collection_id) else {
            return;
        };
        match self.store.link_collection(collection, root.clone()) {
            Ok(write) => {
                effects.push(Effect::Persist(write));
                self.inform(format!(
                    "{SAVING_IN_TEXT} {} in {}",
                    collection.info.name,
                    root.display()
                ));
            }
            Err(error) => self.report_error(format!("{SAVE_TO_FOLDER_FAILED} {error}")),
        }
    }

    fn open_collection_folder(&mut self, root: PathBuf, effects: &mut Vec<Effect>) {
        let (collection, owned) = match self.store.open_folder(&root) {
            Ok(opened) => opened,
            Err(error) => {
                self.import_failed(&root.display().to_string(), error.to_string());
                return;
            }
        };
        let known = self.workspace.collections.len();
        let entry = self.receive_collection(collection, known);
        if let LibraryTarget::Collection { collection_id } = &entry.target {
            let remembered = self.store.remember_folder(collection_id, root, owned);
            self.persist_or_report(remembered, effects);
        }
        self.show_receipt(ImportReceipt {
            added: vec![entry],
            ..ImportReceipt::default()
        });
        self.close_import_dialog();
    }

    fn stop_saving_to_folder(&mut self, collection_id: &str, effects: &mut Vec<Effect>) {
        if let Some(forgotten) = self.store.unlink_collection(collection_id) {
            self.persist_or_report(forgotten, effects);
            self.unsaved.touch_collection(collection_id, self.now);
        }
    }

    pub(super) fn persist_or_report(
        &mut self,
        write: Result<StoreWrite, StoreError>,
        effects: &mut Vec<Effect>,
    ) {
        match write {
            Ok(write) => effects.push(Effect::Persist(write)),
            Err(error) => self.report_error(format!("{SAVE_FAILED} {error}")),
        }
    }
}
