use std::path::PathBuf;

use requestor_core::draft::FileSlot;

use super::tab::TabId;
use super::{Action, AppState, Effect};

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
            _ => {}
        }
    }

    fn attach_request_file(&mut self, file: RequestFile, path: PathBuf) {
        let path = path.to_string_lossy().into_owned();
        let attached = self
            .tab_mut(file.tab)
            .is_some_and(|tab| tab.draft.body.attach_file(file.slot, path));
        if attached {
            self.tab_edited(file.tab);
        }
    }
}
