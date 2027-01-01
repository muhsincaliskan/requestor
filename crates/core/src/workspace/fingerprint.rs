use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;
use std::io::{self, Write};

use serde::Serialize;

use super::Workspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint(u64);

impl Fingerprint {
    fn of(document: &impl Serialize) -> Option<Self> {
        let mut digest = Digest(DefaultHasher::new());
        serde_json::to_writer(&mut digest, document).ok()?;
        Some(Fingerprint(digest.0.finish()))
    }
}

struct Digest(DefaultHasher);

impl Write for Digest {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Workspace {
    pub fn collection_fingerprint(&self, id: &str) -> Option<Fingerprint> {
        Fingerprint::of(self.collection(id)?)
    }

    pub fn environment_fingerprint(&self, id: &str) -> Option<Fingerprint> {
        Fingerprint::of(self.environment(id)?)
    }
}

#[cfg(test)]
mod tests {
    use crate::collection::Collection;
    use crate::workspace::Workspace;

    #[test]
    fn a_fingerprint_changes_only_with_the_collection() {
        let mut workspace = Workspace::default();
        let id = workspace.add_collection(Collection::new("Orders"));
        let before = workspace.collection_fingerprint(&id);
        assert!(before.is_some());
        assert_eq!(workspace.collection_fingerprint(&id), before);
        workspace.collection_mut(&id).unwrap().info.name = "Renamed".to_string();
        assert_ne!(workspace.collection_fingerprint(&id), before);
        assert_eq!(workspace.collection_fingerprint("missing"), None);
    }
}
