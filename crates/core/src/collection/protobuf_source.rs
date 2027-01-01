use serde_json::{json, Map, Value};

const BODY_KEY: &str = "protobuf";
const SCHEMA_KEY: &str = "src";
const MESSAGE_KEY: &str = "message";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProtobufSource {
    pub schema_path: String,
    pub message: String,
}

impl ProtobufSource {
    pub(super) fn from_extra(extra: &Map<String, Value>) -> Option<Self> {
        let stored = extra.get(BODY_KEY)?.as_object()?;
        let text = |key: &str| Some(stored.get(key)?.as_str()?.to_string());
        Some(ProtobufSource {
            schema_path: text(SCHEMA_KEY)?,
            message: text(MESSAGE_KEY)?,
        })
    }

    pub(super) fn store_in(&self, extra: &mut Map<String, Value>) {
        let mut stored = match extra.remove(BODY_KEY) {
            Some(Value::Object(stored)) => stored,
            _ => Map::new(),
        };
        stored.insert(SCHEMA_KEY.to_string(), json!(self.schema_path));
        stored.insert(MESSAGE_KEY.to_string(), json!(self.message));
        extra.insert(BODY_KEY.to_string(), Value::Object(stored));
    }

    pub(super) fn remove_from(extra: &mut Map<String, Value>) {
        if ProtobufSource::from_extra(extra).is_some() {
            extra.remove(BODY_KEY);
        }
    }
}
