use crate::script::JsonKind;

const KINDS: [(JsonKind, &str, &str); 5] = [
    (JsonKind::List, "array", "_.isArray"),
    (JsonKind::Object, "object", "_.isPlainObject"),
    (JsonKind::Text, "string", "_.isString"),
    (JsonKind::Number, "number", "_.isNumber"),
    (JsonKind::Boolean, "boolean", "_.isBoolean"),
];

impl JsonKind {
    pub(super) fn from_chai_name(name: &str) -> Option<Self> {
        KINDS
            .iter()
            .find(|(_, chai, _)| *chai == name)
            .map(|(kind, _, _)| *kind)
    }

    pub(super) fn chai_name(self) -> &'static str {
        self.names().0
    }

    pub(super) fn test_call(self) -> &'static str {
        self.names().1
    }

    pub(super) fn all() -> impl Iterator<Item = JsonKind> {
        KINDS.iter().map(|(kind, _, _)| *kind)
    }

    fn names(self) -> (&'static str, &'static str) {
        KINDS
            .iter()
            .find(|(kind, _, _)| *kind == self)
            .map_or(("", ""), |(_, chai, call)| (*chai, *call))
    }
}
