use saphyr_parser::Marker;
use serde_json::{Map, Value};

use super::YamlProblem;

#[derive(Default)]
pub struct MappingContent {
    entries: Map<String, Value>,
    merged: Vec<Value>,
    key: Option<Key>,
}

pub enum Key {
    Name(String),
    Merge,
}

impl MappingContent {
    pub fn awaits_key(&self) -> bool {
        self.key.is_none()
    }

    pub fn start_entry(&mut self, key: Key, place: Marker) -> Result<(), YamlProblem> {
        if let Key::Name(name) = &key {
            if self.entries.contains_key(name) {
                return Err(YamlProblem::at(
                    place,
                    format!("the key {name} is repeated"),
                ));
            }
        }
        self.key = Some(key);
        Ok(())
    }

    pub fn add(&mut self, value: Value, place: Marker) -> Result<(), YamlProblem> {
        match (self.key.take(), value) {
            (Some(Key::Name(name)), value) => {
                self.entries.insert(name, value);
            }
            (Some(Key::Merge), Value::Array(sources)) if sources.iter().all(Value::is_object) => {
                self.merged.extend(sources);
            }
            (Some(Key::Merge), source @ Value::Object(_)) => self.merged.push(source),
            (Some(Key::Merge), _) => {
                return Err(YamlProblem::at(place, "only a mapping can be merged"));
            }
            (None, _) => {}
        }
        Ok(())
    }

    pub fn into_entries(self) -> Map<String, Value> {
        let mut entries = self.entries;
        for source in self.merged {
            let Value::Object(source) = source else {
                continue;
            };
            for (name, value) in source {
                entries.entry(name).or_insert(value);
            }
        }
        entries
    }
}
