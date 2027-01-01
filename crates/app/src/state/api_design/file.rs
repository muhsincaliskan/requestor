use std::ffi::OsString;
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const BYTE_ORDER_MARK: char = '\u{feff}';
const WINDOWS_LINE_END: &str = "\r\n";
const LINE_END: &str = "\n";
const TEMPORARY_PREFIX: &str = ".";
const TEMPORARY_SUFFIX: &str = ".tmp";
const BYTES_PER_KILOBYTE: u64 = 1024;
pub const MAX_EDITABLE_BYTES: u64 = 512 * BYTES_PER_KILOBYTE;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentFile {
    path: PathBuf,
    digest: Option<u64>,
    has_windows_lines: bool,
    has_byte_order_mark: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskState {
    Unchanged,
    Changed,
}

impl DocumentFile {
    pub fn open(path: PathBuf) -> Result<(Self, String), String> {
        let size = std::fs::metadata(&path).map(|file| file.len());
        if size.is_ok_and(|size| size > MAX_EDITABLE_BYTES) {
            return Err(format!(
                "{} is larger than {} KB; import it instead",
                path.display(),
                MAX_EDITABLE_BYTES / BYTES_PER_KILOBYTE
            ));
        }
        let stored = std::fs::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        let file = DocumentFile {
            path,
            digest: Some(digest_of(&stored)),
            has_windows_lines: uses_windows_lines(&stored),
            has_byte_order_mark: stored.starts_with(BYTE_ORDER_MARK),
        };
        let text = stored.trim_start_matches(BYTE_ORDER_MARK);
        let text = if file.has_windows_lines {
            text.replace(WINDOWS_LINE_END, LINE_END)
        } else {
            text.to_string()
        };
        Ok((file, text))
    }

    pub fn create(path: PathBuf, text: &str) -> Result<Self, String> {
        let mut file = DocumentFile::missing(path);
        file.write(text)?;
        Ok(file)
    }

    pub fn missing(path: PathBuf) -> Self {
        DocumentFile {
            path,
            digest: None,
            has_windows_lines: false,
            has_byte_order_mark: false,
        }
    }

    pub fn based_on(mut self, digest: Option<u64>) -> Self {
        self.digest = digest;
        self
    }

    pub fn digest(&self) -> Option<u64> {
        self.digest
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or(self.path.as_os_str())
            .to_string_lossy()
            .into_owned()
    }

    pub fn disk_state(&self) -> DiskState {
        let unchanged = match std::fs::read_to_string(&self.path) {
            Ok(stored) => self.digest == Some(digest_of(&stored)),
            Err(error) => error.kind() == ErrorKind::NotFound && self.digest.is_none(),
        };
        if unchanged {
            DiskState::Unchanged
        } else {
            DiskState::Changed
        }
    }

    pub fn write(&mut self, text: &str) -> Result<(), String> {
        let stored = self.stored_form(text);
        replace_contents(&self.path, &stored)
            .map_err(|error| format!("Could not save {}: {error}", self.path.display()))?;
        self.digest = Some(digest_of(&stored));
        Ok(())
    }

    fn stored_form(&self, text: &str) -> String {
        let text = if self.has_windows_lines {
            text.replace(LINE_END, WINDOWS_LINE_END)
        } else {
            text.to_string()
        };
        if self.has_byte_order_mark {
            format!("{BYTE_ORDER_MARK}{text}")
        } else {
            text
        }
    }
}

fn uses_windows_lines(text: &str) -> bool {
    let windows = text.matches(WINDOWS_LINE_END).count();
    windows > 0 && windows == text.matches(LINE_END).count()
}

fn replace_contents(path: &Path, contents: &str) -> std::io::Result<()> {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut name = OsString::from(TEMPORARY_PREFIX);
    name.push(target.file_name().unwrap_or_default());
    name.push(format!(".{}{TEMPORARY_SUFFIX}", std::process::id()));
    let temporary = target.with_file_name(name);
    let replaced = write_beside(&target, &temporary, contents)
        .and_then(|()| std::fs::rename(&temporary, &target));
    if replaced.is_err() {
        std::fs::remove_file(&temporary).ok();
    }
    replaced
}

fn write_beside(target: &Path, temporary: &Path, contents: &str) -> std::io::Result<()> {
    let mut file = File::create(temporary)?;
    file.write_all(contents.as_bytes())?;
    if let Ok(existing) = std::fs::metadata(target) {
        file.set_permissions(existing.permissions())?;
    }
    file.sync_all()
}

fn digest_of(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}
