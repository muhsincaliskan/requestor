use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonKind {
    List,
    Object,
    Text,
    Number,
    Boolean,
}

impl JsonKind {
    pub(super) fn matches(self, value: &Value) -> bool {
        match self {
            JsonKind::List => value.is_array(),
            JsonKind::Object => value.is_object(),
            JsonKind::Text => value.is_string(),
            JsonKind::Number => value.is_number(),
            JsonKind::Boolean => value.is_boolean(),
        }
    }
}
