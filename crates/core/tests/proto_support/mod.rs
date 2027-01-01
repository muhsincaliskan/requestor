use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use requestor_core::protobuf::{ProtoSchema, SchemaError};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/protobuf");
pub const CUSTOMER: &str = "shop.v1.Customer";

pub struct Folder(PathBuf);

impl Folder {
    pub fn with(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("requestor-proto-{}-{unique}", std::process::id()));
        for (name, text) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Folder(root)
    }

    pub fn load(&self, name: &str) -> Result<ProtoSchema, SchemaError> {
        ProtoSchema::load(&self.0.join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn load_text(text: &str) -> Result<ProtoSchema, SchemaError> {
    Folder::with(&[("schema.proto", text)]).load("schema.proto")
}

pub fn fixture(name: &str) -> Vec<u8> {
    fs::read(Path::new(FIXTURES).join(name)).unwrap()
}

pub fn customer_schema() -> ProtoSchema {
    ProtoSchema::load(&Path::new(FIXTURES).join("customer.proto")).unwrap()
}
