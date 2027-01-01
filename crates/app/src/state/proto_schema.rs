use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use requestor_core::draft::BodyDraft;
use requestor_core::json_tree::JsonNode;
use requestor_core::protobuf::ProtoSchema;

#[derive(Debug, Default)]
pub struct ProtoSchemaView {
    path: String,
    schema: Option<Result<ProtoSchema, String>>,
    checked: Option<(u64, Option<String>)>,
}

impl ProtoSchemaView {
    pub fn follow(&mut self, path: &str) {
        if self.path != path {
            self.reload(path);
        }
    }

    pub fn reload(&mut self, path: &str) {
        self.path = path.to_string();
        self.checked = None;
        self.schema = (!path.is_empty())
            .then(|| ProtoSchema::load(Path::new(path)).map_err(|error| error.to_string()));
    }

    pub fn file_name(&self) -> Option<&str> {
        Path::new(&self.path).file_name()?.to_str()
    }

    pub fn usable(&self) -> Option<&ProtoSchema> {
        self.schema.as_ref()?.as_ref().ok()
    }

    pub fn failure(&self) -> Option<&str> {
        self.schema.as_ref()?.as_ref().err().map(String::as_str)
    }

    pub fn mismatch(&mut self, body: &BodyDraft) -> Option<&str> {
        let mut hasher = DefaultHasher::new();
        (&body.raw, &body.protobuf.message).hash(&mut hasher);
        let fingerprint = hasher.finish();
        if !matches!(self.checked, Some((known, _)) if known == fingerprint) {
            self.checked = Some((fingerprint, self.found_mismatch(body)));
        }
        self.checked.as_ref()?.1.as_deref()
    }

    fn found_mismatch(&self, body: &BodyDraft) -> Option<String> {
        let message = &body.protobuf.message;
        if message.is_empty() || body.has_placeholders() {
            return None;
        }
        let json = JsonNode::parse(&body.raw)?;
        let error = self.usable()?.encode(message, json).err()?;
        Some(error.to_string())
    }
}
