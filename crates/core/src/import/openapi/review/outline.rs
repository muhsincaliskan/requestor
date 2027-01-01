use serde_json::Value;

use crate::import::openapi::operation::Operation;
use crate::import::openapi::reference::Resolver;
use crate::import::openapi::MAX_OPERATIONS;
use crate::text::scalar_text;
use crate::yaml::{pointer_segment, Places};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApiOutline {
    pub title: String,
    pub version: String,
    pub server: Option<String>,
    pub operations: Vec<OutlinedOperation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlinedOperation {
    pub method: String,
    pub path: String,
    pub name: String,
    pub folder: Option<String>,
    pub line: usize,
    pub(super) pointer: String,
}

impl ApiOutline {
    pub(super) fn of(root: &Value) -> Self {
        let text_at = |pointer: &str| root.pointer(pointer).and_then(scalar_text);
        ApiOutline {
            title: text_at("/info/title").unwrap_or_default(),
            version: text_at("/info/version").unwrap_or_default(),
            server: text_at("/servers/0/url"),
            operations: operations_of(root)
                .iter()
                .map(OutlinedOperation::from)
                .collect(),
        }
    }

    pub(super) fn locate(&mut self, places: &Places) {
        for operation in &mut self.operations {
            operation.line = places.nearest(&operation.pointer).line;
        }
        self.operations.sort_by_key(|operation| operation.line);
    }
}

impl From<&Operation<'_>> for OutlinedOperation {
    fn from(operation: &Operation<'_>) -> Self {
        OutlinedOperation {
            method: operation.method_name(),
            path: operation.path.to_string(),
            name: operation.name(),
            folder: operation.folder().map(str::to_string),
            line: 0,
            pointer: pointer_of(operation),
        }
    }
}

pub(super) fn operations_of(root: &Value) -> Vec<Operation<'_>> {
    let mut resolver = Resolver::new(root);
    root.get("paths")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(path, item)| Some((path.as_str(), resolver.resolve(item)?)))
        .flat_map(|(path, item)| Operation::of_path_item(path, item))
        .take(MAX_OPERATIONS)
        .collect()
}

pub(super) fn pointer_of(operation: &Operation<'_>) -> String {
    format!(
        "/paths/{}/{}",
        pointer_segment(operation.path),
        operation.method
    )
}
