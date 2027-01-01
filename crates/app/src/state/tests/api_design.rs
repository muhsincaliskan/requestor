use std::path::{Path, PathBuf};

use requestor_core::import::openapi::review::DocumentReview;
use requestor_core::workspace::{Session, Workspace};

use super::{state_with, state_with_request, LATER};
use crate::state::{Action, AppState, DesignAction, DesignEffect, Effect, Overlay};

const PETS: &str = "openapi: 3.0.0\ninfo: {title: Pets, version: 1}\npaths:\n  /pets:\n    get:\n      responses: {}\n";
const EDITED: &str = "openapi: 3.0.0 # edited\n";
const OUTSIDE: &str = "openapi: 3.0.1\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "requestor-api-design-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Folder(root)
    }

    fn file(&self, text: &str) -> PathBuf {
        let path = self.0.join("api.yaml");
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn act(state: &mut AppState, action: DesignAction, now: f64) -> Vec<Effect> {
    state.apply(Action::Design(action), now)
}

fn opened(path: &Path) -> AppState {
    let mut state = state_with(Workspace::default());
    act(&mut state, DesignAction::Open(path.to_path_buf()), 0.0);
    state
}

fn edit(state: &mut AppState, text: &str) {
    state.design.as_mut().unwrap().text = text.to_string();
    act(state, DesignAction::Edited, 0.0);
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn an_open_file_is_reviewed_once_and_after_edits() {
    let folder = Folder::new("review");
    let mut state = opened(&folder.file(PETS));
    let effects = state.tick(0.0);
    let Some(Effect::Design(DesignEffect::Review { revision, text })) = effects.into_iter().next()
    else {
        panic!("expected a review");
    };
    let review = DocumentReview::of(&text);
    act(&mut state, DesignAction::Reviewed { revision, review }, 0.0);
    assert!(state.design.as_ref().unwrap().can_become_collection());
    assert!(state.tick(0.1).is_empty());

    edit(&mut state, "openapi: [");
    let stale = DocumentReview::default();
    let review = DesignAction::Reviewed {
        revision,
        review: stale,
    };
    act(&mut state, review, 0.0);
    assert!(state.design.as_ref().unwrap().can_become_collection());
    let broken = DesignAction::Reviewed {
        revision: revision + 1,
        review: DocumentReview::of("openapi: ["),
    };
    act(&mut state, broken, 0.0);
    let design = state.design.as_ref().unwrap();
    assert!(!design.can_become_collection());
    assert!(design.outline.is_some());
}

#[test]
fn edits_are_saved_after_a_quiet_moment_and_on_exit() {
    let folder = Folder::new("autosave");
    let path = folder.file(PETS);
    let mut state = opened(&path);
    edit(&mut state, EDITED);
    state.tick(0.1);
    assert_eq!(read(&path), PETS);
    state.tick(LATER);
    assert_eq!(read(&path), EDITED);
    edit(&mut state, PETS);
    state.flush();
    assert_eq!(read(&path), PETS);
}

#[test]
fn windows_line_ends_and_the_byte_order_mark_survive_an_edit() {
    let folder = Folder::new("lines");
    let path = folder.file("\u{feff}a: 1\r\nb: 2\r\n");
    let mut state = opened(&path);
    assert_eq!(state.design.as_ref().unwrap().text, "a: 1\nb: 2\n");
    edit(&mut state, "a: 1\nb: 3\n");
    state.tick(LATER);
    assert_eq!(read(&path), "\u{feff}a: 1\r\nb: 3\r\n");
}

#[test]
fn a_file_changed_by_another_program_is_never_overwritten_silently() {
    let folder = Folder::new("conflict");
    let path = folder.file(PETS);
    let mut state = opened(&path);
    edit(&mut state, EDITED);
    std::fs::write(&path, OUTSIDE).unwrap();
    state.tick(LATER);
    state.flush();
    assert_eq!(read(&path), OUTSIDE);
    assert!(state.design.as_ref().unwrap().is_conflicted());

    act(&mut state, DesignAction::Close, LATER);
    assert!(state.design.is_some());
    assert_eq!(state.overlay, Some(Overlay::ConfirmCloseDesign));

    act(&mut state, DesignAction::Overwrite, LATER);
    assert_eq!(read(&path), EDITED);
    assert!(!state.design.as_ref().unwrap().is_conflicted());
}

#[test]
fn an_untouched_file_follows_changes_on_disk() {
    let folder = Folder::new("follow");
    let path = folder.file(PETS);
    let mut state = opened(&path);
    std::fs::write(&path, OUTSIDE).unwrap();
    act(&mut state, DesignAction::FollowDisk, 1.0);
    let design = state.design.as_ref().unwrap();
    assert_eq!(design.text, OUTSIDE);
    assert!(!design.is_unsaved());
}

#[test]
fn unsaved_text_returns_after_a_restart_when_autosave_is_off() {
    let folder = Folder::new("session");
    let path = folder.file(PETS);
    let mut state = opened(&path);
    state.workspace.settings.interface.autosave = false;
    edit(&mut state, EDITED);
    state.flush();
    assert_eq!(read(&path), PETS);

    let session: Session = state.workspace.session.clone();
    let restart = |session: Session| {
        state_with(Workspace {
            session,
            ..Workspace::default()
        })
    };
    let restored = restart(session.clone());
    let design = restored.shown_design().unwrap();
    assert_eq!(design.text, EDITED);
    assert!(design.is_unsaved() && !design.is_conflicted());

    std::fs::write(&path, OUTSIDE).unwrap();
    let mut conflicted = restart(session);
    conflicted.flush();
    let mut again = restart(conflicted.workspace.session.clone());
    assert!(again.design.as_ref().unwrap().is_conflicted());
    again.tick(LATER);
    again.flush();
    assert_eq!(read(&path), OUTSIDE);
}

#[test]
fn saving_from_the_close_dialog_checks_the_file_first() {
    let folder = Folder::new("close");
    let path = folder.file(PETS);
    let mut state = opened(&path);
    state.workspace.settings.interface.autosave = false;
    edit(&mut state, EDITED);
    act(&mut state, DesignAction::Close, 0.0);
    std::fs::write(&path, OUTSIDE).unwrap();
    state.overlay = None;
    act(&mut state, DesignAction::SaveAndClose, 0.0);
    assert_eq!(read(&path), OUTSIDE);
    assert_eq!(state.overlay, Some(Overlay::ConfirmCloseDesign));
    act(&mut state, DesignAction::SaveAndClose, 0.0);
    assert_eq!(read(&path), EDITED);
    assert!(state.design.is_none());
}

#[test]
fn the_file_chosen_next_opens_after_the_first_is_settled() {
    let folder = Folder::new("next");
    let path = folder.file(PETS);
    let next = folder.0.join("next.yaml");
    std::fs::write(&next, OUTSIDE).unwrap();
    let mut state = opened(&path);
    state.workspace.settings.interface.autosave = false;
    edit(&mut state, EDITED);
    act(&mut state, DesignAction::Open(next.clone()), 0.0);
    assert_eq!(state.design.as_ref().unwrap().path(), path);
    act(&mut state, DesignAction::ForceClose, 0.0);
    assert_eq!(state.design.as_ref().unwrap().path(), next);
    assert_eq!(read(&path), PETS);
}

#[test]
fn a_file_removed_by_another_program_is_not_recreated() {
    let folder = Folder::new("removed");
    let path = folder.file(PETS);
    let mut state = opened(&path);
    std::fs::remove_file(&path).unwrap();
    act(&mut state, DesignAction::FollowDisk, 0.0);
    assert!(state.design.as_ref().unwrap().is_conflicted());
    edit(&mut state, EDITED);
    state.tick(LATER);
    assert!(!path.exists());
    act(&mut state, DesignAction::Overwrite, LATER);
    assert_eq!(read(&path), EDITED);
}

#[test]
fn a_failed_save_is_tried_again() {
    let folder = Folder::new("retry");
    let path = folder.file(PETS);
    let mut state = opened(&path);
    edit(&mut state, EDITED);
    let blocker = folder
        .0
        .join(format!(".api.yaml.{}.tmp", std::process::id()));
    std::fs::create_dir(&blocker).unwrap();
    state.tick(LATER);
    assert_eq!(read(&path), PETS);
    assert!(state.notice(LATER).is_some());
    std::fs::remove_dir(&blocker).unwrap();
    state.tick(LATER + 1.0);
    assert_eq!(read(&path), PETS);
    state.tick(LATER * 10.0);
    assert_eq!(read(&path), EDITED);
}

#[cfg(unix)]
#[test]
fn saving_keeps_the_permissions_and_the_link_of_the_file() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    const SHARED: u32 = 0o664;
    let folder = Folder::new("link");
    let path = folder.file(PETS);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(SHARED)).unwrap();
    let link = folder.0.join("link.yaml");
    symlink(&path, &link).unwrap();
    let mut state = opened(&link);
    edit(&mut state, EDITED);
    state.tick(LATER);
    assert_eq!(read(&path), EDITED);
    assert!(link.is_symlink());
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, SHARED);
}

#[test]
fn mixed_line_ends_are_left_as_they_are() {
    let folder = Folder::new("mixed");
    let path = folder.file("a: 1\r\nb: 2\n");
    let mut state = opened(&path);
    edit(&mut state, "a: 1\r\nb: 3\n");
    state.tick(LATER);
    assert_eq!(read(&path), "a: 1\r\nb: 3\n");
}

#[test]
fn the_document_shares_the_tab_strip_with_requests() {
    let folder = Folder::new("tabs");
    let path = folder.file(PETS);
    let (mut state, collection, item) = state_with_request();
    let tab = super::open(&mut state, &collection, &item);
    act(&mut state, DesignAction::Open(path), 0.0);
    assert!(state.shown_design().is_some());
    state.apply(Action::ActivateNeighbourTab { forward: true }, 0.0);
    assert_eq!(state.active_tab, Some(tab));
    state.apply(Action::ActivateNeighbourTab { forward: true }, 0.0);
    assert!(state.shown_design().is_some());
    act(&mut state, DesignAction::Close, 0.0);
    assert!(state.design.is_none());
    assert_eq!(state.active_tab, Some(tab));
}

#[test]
fn a_document_becomes_a_collection() {
    let folder = Folder::new("collection");
    let mut state = opened(&folder.file(PETS));
    act(&mut state, DesignAction::CreateCollection, 0.0);
    let collection = &state.workspace.collections[0];
    assert_eq!(collection.info.name, "Pets");
    assert_eq!(collection.request_count(), 1);
}

#[test]
fn a_new_file_is_a_sound_document() {
    let folder = Folder::new("new");
    let path = folder.0.join("new.yaml");
    let mut state = state_with(Workspace::default());
    act(&mut state, DesignAction::Create(path.clone()), 0.0);
    let review = DocumentReview::of(&read(&path));
    assert!(review.problems.is_empty());
    assert_eq!(review.outline.unwrap().operations.len(), 1);
}

#[test]
fn a_missing_file_is_reported() {
    let state = opened(Path::new("/nowhere/api.yaml"));
    assert!(state.design.is_none());
    assert!(state.notice(0.0).is_some());
}
