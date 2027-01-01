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
        let text = |key: &str| {
            stored
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Some(ProtobufSource {
            schema_path: text(SCHEMA_KEY),
            message: text(MESSAGE_KEY),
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
        if extra.get(BODY_KEY).is_some_and(Value::is_object) {
            extra.remove(BODY_KEY);
        }
    }
}
