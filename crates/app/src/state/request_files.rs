use std::path::PathBuf;

use requestor_core::draft::FileSlot;

use super::tab::TabId;
use super::{Action, AppState, Effect};
use crate::response::ResponseFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestFile {
    pub tab: TabId,
    pub slot: FileSlot,
}

impl AppState {
    pub(super) fn dispatch_request_file_action(
        &mut self,
        action: Action,
        effects: &mut Vec<Effect>,
    ) {
        match action {
            Action::ChooseRequestFile(file) => effects.push(Effect::PickRequestFile(file)),
            Action::RequestFilePicked { file, path } => self.attach_request_file(file, path),
            Action::ChooseEncodedBodyLocation(tab) => {
                self.choose_encoded_body_location(tab, effects)
            }
            _ => {}
        }
    }

    fn choose_encoded_body_location(&mut self, tab: TabId, effects: &mut Vec<Effect>) {
        match self.prepare(tab) {
            Some(Ok(request)) => {
                self.warn_about_unresolved(&request);
                effects
                    .extend(ResponseFile::encoded_body(request).map(Effect::PickResponseLocation));
            }
            Some(Err(reason)) => self.warn(reason),
            None => {}
        }
    }

    fn attach_request_file(&mut self, file: RequestFile, path: PathBuf) {
        let path = path.to_string_lossy().into_owned();
        let attached = self
            .tab_mut(file.tab)
            .is_some_and(|tab| tab.attach_file(file.slot, path));
        if attached {
            self.tab_edited(file.tab);
        }
    }
}
