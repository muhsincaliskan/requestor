use requestor_core::collection::{Collection, Item};
use requestor_core::environment::Environment;
use requestor_core::import::ImportedRequest;
use requestor_core::migration::MigrationReport;
use requestor_core::workspace::Workspace;

use super::migration_form::counted;

const OUTLINE_ROWS: usize = 6;
const OPENS_IN_TAB: &str = "Request, opens in a new tab";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewKind {
    Collection,
    Environment,
    Request,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutlineRow {
    pub depth: usize,
    pub method: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReviewEntry {
    pub kind: ReviewKind,
    pub name: String,
    pub contents: String,
    pub repeated: bool,
    pub outline: Vec<OutlineRow>,
    pub hidden_requests: usize,
}

impl ReviewEntry {
    fn collection(collection: &Collection, workspace: &Workspace) -> Self {
        let mut outline = Vec::new();
        outline_items(&collection.item, 0, &mut outline);
        let requests = collection.request_count();
        let shown = outline.iter().filter(|row| row.method.is_some()).count();
        let folders = folder_count(&collection.item);
        let mut contents = format!("Collection, {}", counted(requests, "request"));
        if folders > 0 {
            contents.push_str(&format!(" in {}", counted(folders, "folder")));
        }
        let name = collection.info.name.trim();
        ReviewEntry {
            kind: ReviewKind::Collection,
            name: name.to_string(),
            contents,
            repeated: workspace
                .collections
                .iter()
                .any(|known| known.info.name.trim() == name),
            hidden_requests: requests.saturating_sub(shown),
            outline,
        }
    }

    fn environment(environment: &Environment, workspace: &Workspace) -> Self {
        let name = environment.name.trim();
        ReviewEntry {
            kind: ReviewKind::Environment,
            name: name.to_string(),
            contents: format!(
                "Environment, {}",
                counted(environment.values.len(), "variable")
            ),
            repeated: workspace
                .environments
                .iter()
                .any(|known| known.name.trim() == name),
            outline: Vec::new(),
            hidden_requests: 0,
        }
    }

    pub fn hidden_text(&self) -> Option<String> {
        (self.hidden_requests > 0)
            .then(|| format!("and {}", counted(self.hidden_requests, "more request")))
    }

    fn request(imported: &ImportedRequest) -> Self {
        ReviewEntry {
            kind: ReviewKind::Request,
            name: imported.name.clone(),
            contents: OPENS_IN_TAB.to_string(),
            repeated: false,
            outline: Vec::new(),
            hidden_requests: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportReview {
    pub entries: Vec<ReviewEntry>,
    pub report: MigrationReport,
}

impl ImportReview {
    pub fn new(report: MigrationReport, workspace: &Workspace) -> Self {
        let collections = report
            .collections
            .iter()
            .map(|collection| ReviewEntry::collection(collection, workspace));
        let environments = report
            .environments
            .iter()
            .map(|environment| ReviewEntry::environment(environment, workspace));
        let requests = report.requests.iter().map(ReviewEntry::request);
        ImportReview {
            entries: collections.chain(environments).chain(requests).collect(),
            report,
        }
    }

    pub fn repeated_names(&self) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|entry| entry.repeated)
            .map(|entry| entry.name.as_str())
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn opens_only_requests(&self) -> bool {
        self.entries
            .iter()
            .all(|entry| entry.kind == ReviewKind::Request)
    }
}

fn outline_items(items: &[Item], depth: usize, rows: &mut Vec<OutlineRow>) {
    for item in items {
        if rows.len() == OUTLINE_ROWS {
            return;
        }
        let method = (!item.is_folder()).then(|| item.method_name().unwrap_or_default());
        rows.push(OutlineRow {
            depth,
            method: method.map(str::to_string),
            name: item.display_name().to_string(),
        });
        outline_items(item.children(), depth + 1, rows);
    }
}

fn folder_count(items: &[Item]) -> usize {
    items
        .iter()
        .filter(|item| item.is_folder())
        .map(|folder| 1 + folder_count(folder.children()))
        .sum()
}
