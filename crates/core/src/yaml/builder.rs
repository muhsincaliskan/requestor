use saphyr_parser::{Event, Marker};
use serde_json::Value;

use super::anchors::Anchors;
use super::mapping::{Key, MappingContent};
use super::scalar::Scalar;
use super::{YamlProblem, MAX_DEPTH};

const MERGE_KEY: &str = "<<";

#[derive(Default)]
pub struct TreeBuilder {
    root: Option<Value>,
    open: Vec<Container>,
    anchors: Anchors,
    documents: usize,
}

struct Container {
    anchor: usize,
    content: Content,
}

enum Content {
    Sequence(Vec<Value>),
    Mapping(MappingContent),
}

impl TreeBuilder {
    pub fn accept(&mut self, event: Event<'_>, place: Marker) -> Result<(), YamlProblem> {
        if self.documents > 1 && has_content(&event) {
            return Err(YamlProblem::at(
                place,
                "only one YAML document per file is supported",
            ));
        }
        match event {
            Event::DocumentStart(_) => {
                self.documents += 1;
                Ok(())
            }
            Event::Alias(anchor) => self.repeat(anchor, place),
            Event::Scalar(text, style, anchor, tag) => {
                self.add_scalar(Scalar { text, style, tag }, anchor, place)
            }
            Event::SequenceStart(anchor, _) => {
                self.open(anchor, Content::Sequence(Vec::new()), place)
            }
            Event::MappingStart(anchor, _) => {
                self.open(anchor, Content::Mapping(MappingContent::default()), place)
            }
            Event::SequenceEnd | Event::MappingEnd => self.close(place),
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => Ok(()),
        }
    }

    pub fn into_root(self) -> Value {
        self.root.unwrap_or_default()
    }

    fn open(&mut self, anchor: usize, content: Content, place: Marker) -> Result<(), YamlProblem> {
        if self.open.len() >= MAX_DEPTH {
            return Err(YamlProblem::too_deep(place));
        }
        if self.awaits_key() {
            return Err(YamlProblem::at(place, "a key must be plain text"));
        }
        self.open.push(Container { anchor, content });
        Ok(())
    }

    fn close(&mut self, place: Marker) -> Result<(), YamlProblem> {
        match self.open.pop() {
            Some(Container { anchor, content }) => self.add(content.into_value(), anchor, place),
            None => Ok(()),
        }
    }

    fn add_scalar(
        &mut self,
        scalar: Scalar<'_>,
        anchor: usize,
        place: Marker,
    ) -> Result<(), YamlProblem> {
        if !self.awaits_key() {
            return self.add(scalar.to_value(), anchor, place);
        }
        let name = scalar.text.to_string();
        self.anchors
            .remember(anchor, &Value::String(name.clone()), place)?;
        let key = if scalar.is_plain() && name == MERGE_KEY {
            Key::Merge
        } else {
            Key::Name(name)
        };
        self.start_entry(key, place)
    }

    fn repeat(&mut self, anchor: usize, place: Marker) -> Result<(), YamlProblem> {
        let value = self.anchors.repeat(anchor, self.open.len(), place)?;
        if !self.awaits_key() {
            return self.place(value, place);
        }
        match value {
            Value::String(name) => self.start_entry(Key::Name(name), place),
            Value::Null | Value::Bool(_) | Value::Number(_) => {
                self.start_entry(Key::Name(value.to_string()), place)
            }
            _ => Err(YamlProblem::at(place, "a key must be plain text")),
        }
    }

    fn add(&mut self, value: Value, anchor: usize, place: Marker) -> Result<(), YamlProblem> {
        self.anchors.remember(anchor, &value, place)?;
        self.place(value, place)
    }

    fn place(&mut self, value: Value, place: Marker) -> Result<(), YamlProblem> {
        match self.open.last_mut() {
            None => {
                self.root.get_or_insert(value);
            }
            Some(Container {
                content: Content::Sequence(items),
                ..
            }) => items.push(value),
            Some(Container {
                content: Content::Mapping(mapping),
                ..
            }) => mapping.add(value, place)?,
        }
        Ok(())
    }

    fn start_entry(&mut self, key: Key, place: Marker) -> Result<(), YamlProblem> {
        match self.mapping() {
            Some(mapping) => mapping.start_entry(key, place),
            None => Ok(()),
        }
    }

    fn awaits_key(&mut self) -> bool {
        self.mapping().is_some_and(|mapping| mapping.awaits_key())
    }

    fn mapping(&mut self) -> Option<&mut MappingContent> {
        match &mut self.open.last_mut()?.content {
            Content::Mapping(mapping) => Some(mapping),
            Content::Sequence(_) => None,
        }
    }
}

impl Content {
    fn into_value(self) -> Value {
        match self {
            Content::Sequence(items) => Value::Array(items),
            Content::Mapping(mapping) => Value::Object(mapping.into_entries()),
        }
    }
}

fn has_content(event: &Event<'_>) -> bool {
    match event {
        Event::Scalar(text, ..) => !text.is_empty(),
        Event::Alias(_) | Event::SequenceStart(..) | Event::MappingStart(..) => true,
        _ => false,
    }
}
