use std::collections::HashMap;

use serde_json::Value;

use super::finding::Findings;
use super::outline::{operations_of, pointer_of};
use crate::import::openapi::operation::Operation;
use crate::import::openapi::reference::{Resolver, REFERENCE_KEY};
use crate::yaml::pointer_segment;

const REQUIRED_INFO: [&str; 2] = ["title", "version"];
const PATHS_POINTER: &str = "/paths";
const PATH_START: char = '/';
const PATH_LOCATION: &str = "path";
const VERSIONS_REQUIRING_RESPONSES: &str = "3.0";
const SAMPLE_KEYS: [&str; 5] = ["example", "examples", "default", "enum", "const"];

pub fn run(root: &Value, findings: &mut Findings) {
    check_info(root, findings);
    check_paths(root, findings);
    check_operations(root, findings);
    check_references(root, root, &mut String::new(), findings);
}

fn check_info(root: &Value, findings: &mut Findings) {
    for key in REQUIRED_INFO {
        if root.pointer(&format!("/info/{key}")).is_none() {
            findings.add("/info", format!("info.{key} is missing"));
        }
    }
}

fn check_paths(root: &Value, findings: &mut Findings) {
    let Some(paths) = root.get("paths") else {
        if root.get("webhooks").is_none() && root.get("components").is_none() {
            findings.add("", "paths is missing");
        }
        return;
    };
    let Some(paths) = paths.as_object() else {
        if !paths.is_null() {
            findings.add(PATHS_POINTER, "paths must map each path to its operations");
        }
        return;
    };
    for path in paths.keys() {
        let is_extension = path.starts_with("x-");
        if !path.starts_with(PATH_START) && !is_extension {
            findings.add(
                format!("{PATHS_POINTER}/{}", pointer_segment(path)),
                format!("the path {path} must start with {PATH_START}"),
            );
        }
    }
}

fn check_operations(root: &Value, findings: &mut Findings) {
    let version = root.get("openapi").and_then(crate::text::scalar_text);
    let needs_responses =
        version.is_some_and(|version| version.starts_with(VERSIONS_REQUIRING_RESPONSES));
    let mut known_ids: HashMap<&str, String> = HashMap::new();
    for operation in operations_of(root) {
        let pointer = pointer_of(&operation);
        let label = format!("{} {}", operation.method_name(), operation.path);
        if needs_responses && operation.spec.get("responses").is_none() {
            findings.add(&pointer, format!("{label} has no responses"));
        }
        if let Some(id) = operation.spec.get("operationId").and_then(Value::as_str) {
            if let Some(first) = known_ids.get(id) {
                findings.add(
                    format!("{pointer}/operationId"),
                    format!("operationId {id} is already used by {first}"),
                );
            } else {
                known_ids.insert(id, label.clone());
            }
        }
        check_path_parameters(root, &operation, &pointer, findings);
    }
}

fn check_path_parameters(
    root: &Value,
    operation: &Operation<'_>,
    pointer: &str,
    findings: &mut Findings,
) {
    let Some(declared) = declared_path_parameters(root, operation) else {
        return;
    };
    let expected = template_names(operation.path);
    for name in &expected {
        if !declared.contains(name) {
            findings.add(
                pointer,
                format!("the path parameter {{{name}}} is not described"),
            );
        }
    }
    for name in declared.iter().filter(|name| !expected.contains(name)) {
        findings.add(
            pointer,
            format!(
                "the path parameter {name} is not part of {}",
                operation.path
            ),
        );
    }
}

fn declared_path_parameters<'a>(
    root: &'a Value,
    operation: &Operation<'a>,
) -> Option<Vec<&'a str>> {
    let mut resolver = Resolver::new(root);
    let mut names = Vec::new();
    let lists = [operation.path_item, operation.spec]
        .into_iter()
        .filter_map(|holder| holder.get("parameters")?.as_array());
    for parameter in lists.flatten() {
        let parameter = resolver.resolve(parameter)?;
        let location = parameter.get("in").and_then(Value::as_str);
        let name = parameter.get("name").and_then(Value::as_str);
        names.extend(name.filter(|name| location == Some(PATH_LOCATION) && !names.contains(name)));
    }
    Some(names)
}

fn template_names(path: &str) -> Vec<&str> {
    path.split('{')
        .skip(1)
        .filter_map(|rest| Some(rest.split_once('}')?.0))
        .collect()
}

fn check_references(root: &Value, value: &Value, pointer: &mut String, findings: &mut Findings) {
    match value {
        Value::Object(entries) => {
            for (key, entry) in entries {
                if SAMPLE_KEYS.contains(&key.as_str()) {
                    continue;
                }
                let broken = entry.as_str().filter(|reference| {
                    key == REFERENCE_KEY && Resolver::is_broken_local(root, reference)
                });
                descend(pointer, &pointer_segment(key), |pointer| {
                    if let Some(reference) = broken {
                        findings.add(pointer.as_str(), format!("{reference} does not exist"));
                    }
                    check_references(root, entry, pointer, findings);
                });
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                descend(pointer, &index.to_string(), |pointer| {
                    check_references(root, item, pointer, findings);
                });
            }
        }
        _ => {}
    }
}

fn descend(pointer: &mut String, segment: &str, visit: impl FnOnce(&mut String)) {
    let parent = pointer.len();
    pointer.push(PATH_START);
    pointer.push_str(segment);
    visit(pointer);
    pointer.truncate(parent);
}
