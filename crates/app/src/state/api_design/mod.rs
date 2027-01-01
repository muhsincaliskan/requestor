mod actions;
mod file;

use std::path::{Path, PathBuf};

use requestor_core::import::openapi::review::{ApiOutline, DocumentProblem, DocumentReview};
use requestor_core::workspace::SessionApiDesign;

use super::autosave::QUIET_SECONDS;
pub use actions::{DesignAction, DesignEffect};
use file::{DiskState, DocumentFile};

const REVIEW_DELAY_SECONDS: f64 = 0.3;
const RETRY_DELAY_SECONDS: f64 = 5.0;
const NEW_DOCUMENT: &str = include_str!("new_document.yaml");

pub struct ApiDesign {
    file: DocumentFile,
    pub text: String,
    pub outline: Option<ApiOutline>,
    pub problems: Vec<DocumentProblem>,
    is_outline_outdated: bool,
    pub revealed_line: Option<usize>,
    pub is_freshly_opened: bool,
    unsaved: bool,
    conflicted: bool,
    edited_at: Option<f64>,
    revision: u64,
    review_due_at: Option<f64>,
    successor: Option<Successor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Successor {
    Open(PathBuf),
    Create(PathBuf),
}

impl ApiDesign {
    pub fn open(path: PathBuf, now: f64) -> Result<Self, String> {
        let (file, text) = DocumentFile::open(path)?;
        Ok(ApiDesign::new(file, text, now))
    }

    pub fn create(path: PathBuf, now: f64) -> Result<Self, String> {
        let file = DocumentFile::create(path, NEW_DOCUMENT)?;
        Ok(ApiDesign::new(file, NEW_DOCUMENT.to_string(), now))
    }

    pub fn from_session(stored: &SessionApiDesign, now: f64) -> Option<Self> {
        let opened = ApiDesign::open(stored.path.clone(), now);
        let Some(unsaved_text) = &stored.unsaved_text else {
            return opened.ok();
        };
        let mut design = opened.unwrap_or_else(|_| {
            ApiDesign::new(
                DocumentFile::missing(stored.path.clone()),
                String::new(),
                now,
            )
        });
        if design.text != *unsaved_text {
            design.file = design.file.based_on(stored.saved_digest);
            design.text.clone_from(unsaved_text);
            design.mark_edited(now);
            design.conflicted = design.file.disk_state() == DiskState::Changed;
        }
        Some(design)
    }

    pub fn to_session(&self) -> SessionApiDesign {
        SessionApiDesign {
            path: self.path().to_path_buf(),
            unsaved_text: self.unsaved.then(|| self.text.clone()),
            saved_digest: self.file.digest().filter(|_| self.unsaved),
        }
    }

    fn new(file: DocumentFile, text: String, now: f64) -> Self {
        ApiDesign {
            file,
            text,
            outline: None,
            problems: Vec::new(),
            is_outline_outdated: false,
            revealed_line: None,
            is_freshly_opened: true,
            unsaved: false,
            conflicted: false,
            edited_at: None,
            revision: 0,
            review_due_at: Some(now),
            successor: None,
        }
    }

    pub fn path(&self) -> &Path {
        self.file.path()
    }

    pub fn name(&self) -> String {
        self.file.name()
    }

    pub fn can_become_collection(&self) -> bool {
        let has_operations = self
            .outline
            .as_ref()
            .is_some_and(|outline| !outline.operations.is_empty());
        has_operations && !self.is_outline_outdated
    }

    pub fn is_unsaved(&self) -> bool {
        self.unsaved
    }

    pub fn is_conflicted(&self) -> bool {
        self.conflicted
    }

    pub fn mark_edited(&mut self, now: f64) {
        self.unsaved = true;
        self.edited_at = Some(now);
        self.revision += 1;
        self.review_due_at = Some(now + REVIEW_DELAY_SECONDS);
    }

    pub fn save(&mut self, now: f64) -> Result<(), String> {
        if !self.unsaved || self.conflicted {
            return Ok(());
        }
        if self.file.disk_state() == DiskState::Changed {
            self.conflicted = true;
            return Ok(());
        }
        self.overwrite(now)
    }

    pub fn overwrite(&mut self, now: f64) -> Result<(), String> {
        self.edited_at = Some(now + RETRY_DELAY_SECONDS);
        self.file.write(&self.text)?;
        self.edited_at = None;
        self.unsaved = false;
        self.conflicted = false;
        Ok(())
    }

    pub fn reload(&mut self, now: f64) -> Result<(), String> {
        let (file, text) = DocumentFile::open(self.path().to_path_buf())?;
        self.file = file;
        self.text = text;
        self.mark_edited(now);
        self.unsaved = false;
        self.conflicted = false;
        self.edited_at = None;
        self.is_freshly_opened = true;
        Ok(())
    }

    pub fn follow_disk(&mut self, now: f64) {
        if self.file.disk_state() == DiskState::Unchanged {
            return;
        }
        if self.unsaved || self.reload(now).is_err() {
            self.unsaved = true;
            self.conflicted = true;
        }
    }

    pub fn seconds_until_autosave(&self, now: f64) -> Option<f64> {
        let edited = self
            .edited_at
            .filter(|_| self.unsaved && !self.conflicted)?;
        Some((QUIET_SECONDS - (now - edited)).max(0.0))
    }

    pub fn seconds_until_review(&self, now: f64) -> Option<f64> {
        self.review_due_at.map(|due| (due - now).max(0.0))
    }

    pub fn take_due_review(&mut self, now: f64) -> Option<DesignEffect> {
        self.review_due_at.take_if(|due| *due <= now)?;
        Some(DesignEffect::Review {
            revision: self.revision,
            text: self.text.clone(),
        })
    }

    pub fn adopt_review(&mut self, revision: u64, review: DocumentReview) {
        if revision != self.revision {
            return;
        }
        self.is_outline_outdated = review.outline.is_none();
        if review.outline.is_some() || self.text.trim().is_empty() {
            self.outline = review.outline;
        }
        self.problems = review.problems;
    }
}

impl Successor {
    pub fn path(&self) -> &Path {
        match self {
            Successor::Open(path) | Successor::Create(path) => path,
        }
    }

    pub fn into_design(self, now: f64) -> Result<ApiDesign, String> {
        match self {
            Successor::Open(path) => ApiDesign::open(path, now),
            Successor::Create(path) => ApiDesign::create(path, now),
        }
    }
}
