use std::path::PathBuf;

use requestor_core::import::import_file_text;
use requestor_core::import::openapi::review::DocumentReview;

use super::{ApiDesign, Successor};
use crate::state::{Action, AppState, Effect, Overlay};

#[derive(Debug)]
pub enum DesignAction {
    ChooseFile,
    ChooseNewFile,
    Open(PathBuf),
    Create(PathBuf),
    Show,
    Edited,
    Save,
    Overwrite,
    Reload,
    FollowDisk,
    Reveal(usize),
    Reviewed {
        revision: u64,
        review: DocumentReview,
    },
    CreateCollection,
    Close,
    SaveAndClose,
    ForceClose,
}

#[derive(Debug)]
pub enum DesignEffect {
    PickFile,
    PickNewFile,
    Review { revision: u64, text: String },
}

impl AppState {
    pub fn shown_design(&self) -> Option<&ApiDesign> {
        self.design.as_ref().filter(|_| self.active_tab.is_none())
    }

    pub(in crate::state) fn dispatch_design_action(
        &mut self,
        action: DesignAction,
        effects: &mut Vec<Effect>,
    ) {
        match action {
            DesignAction::ChooseFile => effects.push(Effect::Design(DesignEffect::PickFile)),
            DesignAction::ChooseNewFile => effects.push(Effect::Design(DesignEffect::PickNewFile)),
            DesignAction::Open(path) => self.succeed_design(Successor::Open(path)),
            DesignAction::Create(path) => self.succeed_design(Successor::Create(path)),
            DesignAction::Show => {
                self.show_design();
                self.dispatch_design_change(DesignAction::FollowDisk);
            }
            DesignAction::CreateCollection => self.create_collection_from_design(),
            DesignAction::Close => self.close_design(),
            DesignAction::SaveAndClose => self.save_and_close_design(),
            DesignAction::ForceClose => self.force_close_design(),
            change => self.dispatch_design_change(change),
        }
    }

    fn dispatch_design_change(&mut self, action: DesignAction) {
        self.change_design(|design, now| match action {
            DesignAction::Edited => {
                design.mark_edited(now);
                Ok(())
            }
            DesignAction::Reveal(line) => {
                design.revealed_line = Some(line);
                Ok(())
            }
            DesignAction::Reviewed { revision, review } => {
                design.adopt_review(revision, review);
                Ok(())
            }
            DesignAction::Save => design.save(now),
            DesignAction::Overwrite => design.overwrite(now),
            DesignAction::Reload => design.reload(now),
            DesignAction::FollowDisk => {
                design.follow_disk(now);
                Ok(())
            }
            _ => Ok(()),
        });
    }

    fn change_design(
        &mut self,
        change: impl FnOnce(&mut ApiDesign, f64) -> Result<(), String>,
    ) -> bool {
        let now = self.now;
        let Some(design) = &mut self.design else {
            return false;
        };
        let was_unsaved = design.is_unsaved();
        let changed = change(design, now);
        if was_unsaved || design.is_unsaved() {
            self.unsaved.touch_session(now);
        }
        match changed {
            Ok(()) => true,
            Err(reason) => {
                self.report_error(reason);
                false
            }
        }
    }

    fn succeed_design(&mut self, successor: Successor) {
        if self
            .design
            .as_ref()
            .is_some_and(|design| design.path() == successor.path())
        {
            self.show_design();
            return;
        }
        if !self.settle_design() {
            if let Some(design) = &mut self.design {
                design.successor = Some(successor);
            }
            return;
        }
        self.open_successor(successor);
    }

    fn open_successor(&mut self, successor: Successor) {
        match successor.into_design(self.now) {
            Ok(design) => {
                self.design = Some(design);
                self.show_design();
            }
            Err(reason) => self.report_error(reason),
        }
    }

    pub(in crate::state) fn show_design(&mut self) {
        if self.design.is_none() {
            return;
        }
        if let Some(previous) = self.active_mut() {
            previous.release_display();
        }
        self.active_tab = None;
        self.unsaved.touch_session(self.now);
    }

    fn settle_design(&mut self) -> bool {
        if self.interface().autosave {
            self.change_design(|design, now| design.save(now));
        }
        let needs_answer = self.design.as_ref().is_some_and(ApiDesign::is_unsaved);
        if needs_answer {
            self.show_design();
            self.overlay = Some(Overlay::ConfirmCloseDesign);
        }
        !needs_answer
    }

    fn save_and_close_design(&mut self) {
        let saved = self.change_design(|design, now| {
            if design.is_conflicted() {
                design.overwrite(now)
            } else {
                design.save(now)
            }
        });
        if !saved {
            return;
        }
        if self.design.as_ref().is_some_and(ApiDesign::is_conflicted) {
            self.overlay = Some(Overlay::ConfirmCloseDesign);
        } else {
            self.force_close_design();
        }
    }

    fn close_design(&mut self) {
        if let Some(design) = &mut self.design {
            design.successor = None;
        }
        if self.settle_design() {
            self.force_close_design();
        }
    }

    fn force_close_design(&mut self) {
        let successor = self.design.take().and_then(|design| design.successor);
        if self.active_tab.is_none() {
            self.active_tab = self.tabs.last().map(|tab| tab.id);
        }
        self.unsaved.touch_session(self.now);
        if let Some(successor) = successor {
            self.open_successor(successor);
        }
    }

    fn create_collection_from_design(&mut self) {
        let Some(design) = &self.design else { return };
        let source = design.name();
        let imported = import_file_text(&design.text, design.path());
        self.import(&source, imported);
    }

    pub(in crate::state) fn autosave_design(&mut self, now: f64) {
        let is_due = self
            .design
            .as_ref()
            .and_then(|design| design.seconds_until_autosave(now))
            .is_some_and(|wait| wait <= 0.0);
        if is_due && self.interface().autosave {
            self.change_design(|design, now| design.save(now));
        }
    }

    pub(in crate::state) fn seconds_until_design_work(&self, now: f64) -> Option<f64> {
        let design = self.design.as_ref()?;
        let autosave = design
            .seconds_until_autosave(now)
            .filter(|_| self.interface().autosave);
        [autosave, design.seconds_until_review(now)]
            .into_iter()
            .flatten()
            .reduce(f64::min)
    }

    pub(in crate::state) fn due_design_review(&mut self, now: f64) -> Option<Effect> {
        let review = self.design.as_mut()?.take_due_review(now)?;
        Some(Effect::Design(review))
    }
}

impl From<DesignAction> for Action {
    fn from(action: DesignAction) -> Self {
        Action::Design(action)
    }
}
