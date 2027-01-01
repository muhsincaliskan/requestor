use requestor_core::migration::MigrationFailure;

use super::migration_form::counted;
use super::overlay::LibraryTarget;

const LIFETIME_SECONDS: f64 = 12.0;
const MAX_LISTED_NAMES: usize = 3;
const NOTHING_IMPORTED: &str = "Nothing was imported";
const OPENED_IN_TAB: &str = "In a new tab, not saved to a collection yet.";
const UNDO_REMOVES_COPY: &str = "Undo removes the one just added.";
const COLLECTION_NOUN: &str = "collection";
const ENVIRONMENT_NOUN: &str = "environment";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptTone {
    Success,
    Repeated,
    Problem,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedEntry {
    pub target: LibraryTarget,
    pub name: String,
    pub size: usize,
    pub same_name_count: usize,
}

impl ImportedEntry {
    fn is_collection(&self) -> bool {
        matches!(self.target, LibraryTarget::Collection { .. })
    }

    fn is_repeated(&self) -> bool {
        self.same_name_count > 1
    }

    fn title(&self) -> String {
        if self.is_repeated() {
            format!("{} was already here", self.name)
        } else {
            format!("Imported {}", self.name)
        }
    }

    fn detail(&self) -> String {
        let (noun, contents) = if self.is_collection() {
            (COLLECTION_NOUN, counted(self.size, "request"))
        } else {
            (ENVIRONMENT_NOUN, counted(self.size, "variable"))
        };
        if self.is_repeated() {
            let copies = counted(self.same_name_count, noun);
            format!("You now have {copies} with this name. {UNDO_REMOVES_COPY}")
        } else {
            format!("Added to your {noun}s with {contents}.")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImportReceipt {
    pub added: Vec<ImportedEntry>,
    pub opened: Vec<String>,
    pub failures: Vec<MigrationFailure>,
    pub warnings: Vec<String>,
}

impl ImportReceipt {
    pub fn failed(source: &str, reason: String) -> Self {
        ImportReceipt {
            failures: vec![MigrationFailure {
                source: source.to_string(),
                reason,
            }],
            ..ImportReceipt::default()
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.added.is_empty()
    }

    pub fn first_collection_id(&self) -> Option<&str> {
        self.added.iter().find_map(|entry| match &entry.target {
            LibraryTarget::Collection { collection_id } => Some(collection_id.as_str()),
            _ => None,
        })
    }

    pub fn tone(&self) -> ReceiptTone {
        let imported_nothing = self.added.is_empty() && self.opened.is_empty();
        if imported_nothing || !self.failures.is_empty() {
            ReceiptTone::Problem
        } else if self.added.iter().any(ImportedEntry::is_repeated) {
            ReceiptTone::Repeated
        } else {
            ReceiptTone::Success
        }
    }

    pub fn title(&self) -> String {
        match (self.added.as_slice(), self.opened.as_slice()) {
            ([], []) => match self.failures.as_slice() {
                [failure] => format!("Could not import {}", failure.source),
                _ => NOTHING_IMPORTED.to_string(),
            },
            ([entry], []) => entry.title(),
            ([], [name]) => format!("Opened {name}"),
            ([], names) => format!("Opened {}", counted(names.len(), "request")),
            (entries, _) => format!("Imported {}", counted_by_kind(entries)),
        }
    }

    pub fn details(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match (self.added.as_slice(), self.opened.as_slice()) {
            ([entry], []) => lines.push(entry.detail()),
            ([], [_]) => lines.push(OPENED_IN_TAB.to_string()),
            _ => {
                lines.extend(self.repeated_line());
                lines.extend(self.opened_line());
            }
        }
        lines.extend(self.failure_line());
        lines.extend(self.warning_line());
        lines
    }

    fn repeated_line(&self) -> Option<String> {
        let names: Vec<&str> = self
            .added
            .iter()
            .filter(|entry| entry.is_repeated())
            .map(|entry| entry.name.as_str())
            .collect();
        (!names.is_empty())
            .then(|| format!("Already here, so added again: {}.", shortened_list(&names)))
    }

    fn opened_line(&self) -> Option<String> {
        let opened = self.opened.len();
        (opened > 0 && !self.added.is_empty())
            .then(|| format!("Also opened {} in tabs.", counted(opened, "request")))
    }

    fn failure_line(&self) -> Option<String> {
        let first = self.failures.first()?;
        let others = self.failures.len() - 1;
        let imported_nothing = self.added.is_empty() && self.opened.is_empty();
        Some(match (imported_nothing, others) {
            (true, 0) => first.reason.clone(),
            (_, 0) => format!("Not imported: {} ({})", first.source, first.reason),
            _ => format!(
                "Not imported: {} ({}) and {others} more",
                first.source, first.reason
            ),
        })
    }

    fn warning_line(&self) -> Option<String> {
        let first = self.warnings.first()?;
        Some(match self.warnings.len() - 1 {
            0 => first.clone(),
            others => format!("{first} (and {})", counted(others, "more warning")),
        })
    }
}

fn counted_by_kind(entries: &[ImportedEntry]) -> String {
    let collections = entries.iter().filter(|entry| entry.is_collection()).count();
    let environments = entries.len() - collections;
    [
        (collections, COLLECTION_NOUN),
        (environments, ENVIRONMENT_NOUN),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, noun)| counted(count, noun))
    .collect::<Vec<_>>()
    .join(" and ")
}

fn shortened_list(names: &[&str]) -> String {
    let listed = names[..names.len().min(MAX_LISTED_NAMES)].join(", ");
    match names.len().saturating_sub(MAX_LISTED_NAMES) {
        0 => listed,
        others => format!("{listed} and {others} more"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportToast {
    pub receipt: ImportReceipt,
    visible_since: f64,
}

impl ImportToast {
    pub fn new(receipt: ImportReceipt, now: f64) -> Self {
        ImportToast {
            receipt,
            visible_since: now,
        }
    }

    pub fn keep_open(&mut self, now: f64) {
        self.visible_since = now;
    }

    pub fn expires_in(&self, now: f64) -> Option<f64> {
        let left = LIFETIME_SECONDS - (now - self.visible_since);
        (left > 0.0).then_some(left)
    }
}
