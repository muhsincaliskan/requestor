use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use super::error::SchemaError;
use super::syntax::FileDeclaration;

const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const WELL_KNOWN_LABEL: &str = "google/protobuf";
const WELL_KNOWN_TEXT: &str = include_str!("well_known.proto");
const WELL_KNOWN_IMPORTS: [&str; 7] = [
    "google/protobuf/any.proto",
    "google/protobuf/duration.proto",
    "google/protobuf/empty.proto",
    "google/protobuf/field_mask.proto",
    "google/protobuf/struct.proto",
    "google/protobuf/timestamp.proto",
    "google/protobuf/wrappers.proto",
];

pub struct SourceSet {
    pub files: Vec<FileDeclaration>,
    pub well_known: FileDeclaration,
    pub missing_imports: Vec<String>,
}

impl SourceSet {
    pub fn starting_at(path: &Path) -> Result<Self, SchemaError> {
        let mut sources = SourceSet {
            files: Vec::new(),
            well_known: parsed(WELL_KNOWN_TEXT, WELL_KNOWN_LABEL)?,
            missing_imports: Vec::new(),
        };
        let mut read = HashSet::from([identity(path)]);
        let mut pending = vec![path.to_path_buf()];
        while let Some(next) = pending.pop() {
            let file = parsed(&text_of(&next)?, &label(&next))?;
            for import in &file.imports {
                match sources.locate(import, path) {
                    Some(found) if read.insert(identity(&found)) => pending.push(found),
                    _ => {}
                }
            }
            sources.files.push(file);
        }
        Ok(sources)
    }

    fn locate(&mut self, import: &str, root: &Path) -> Option<PathBuf> {
        if WELL_KNOWN_IMPORTS.contains(&import) {
            return None;
        }
        let found = root
            .ancestors()
            .skip(1)
            .filter(|_| stays_inside(import))
            .map(|folder| folder.join(import))
            .find(|candidate| candidate.is_file());
        if found.is_none() {
            self.missing_imports.push(import.to_string());
        }
        found
    }
}

fn stays_inside(import: &str) -> bool {
    Path::new(import)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

fn identity(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn label(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn parsed(text: &str, file: &str) -> Result<FileDeclaration, SchemaError> {
    FileDeclaration::parse(text).map_err(|problem| SchemaError::Syntax {
        file: file.to_string(),
        problem,
    })
}

fn text_of(path: &Path) -> Result<String, SchemaError> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| SchemaError::Unreadable {
            file: label(path),
            reason: error.to_string(),
        })?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(SchemaError::TooLarge { file: label(path) });
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
