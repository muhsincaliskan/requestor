use std::collections::HashMap;

use saphyr_parser::Marker;
use serde_json::Value;

use super::{YamlProblem, MAX_DEPTH};

const MAX_COPIED_BYTES: usize = 32 * 1024 * 1024;
const NODE_BYTES: usize = 64;
const NO_ANCHOR: usize = 0;

#[derive(Default)]
pub struct Anchors {
    values: HashMap<usize, Anchored>,
    copied_bytes: usize,
}

struct Anchored {
    value: Value,
    extent: Extent,
}

#[derive(Clone, Copy, Default)]
struct Extent {
    bytes: usize,
    depth: usize,
}

impl Anchors {
    pub fn remember(
        &mut self,
        anchor: usize,
        value: &Value,
        place: Marker,
    ) -> Result<(), YamlProblem> {
        if anchor == NO_ANCHOR {
            return Ok(());
        }
        let extent = Extent::of(value);
        self.charge(extent, place)?;
        let value = value.clone();
        self.values.insert(anchor, Anchored { value, extent });
        Ok(())
    }

    pub fn repeat(
        &mut self,
        anchor: usize,
        depth: usize,
        place: Marker,
    ) -> Result<Value, YamlProblem> {
        let extent = match self.values.get(&anchor) {
            Some(anchored) => anchored.extent,
            None => return Err(YamlProblem::at(place, "an alias refers to itself")),
        };
        if depth + extent.depth > MAX_DEPTH {
            return Err(YamlProblem::too_deep(place));
        }
        self.charge(extent, place)?;
        Ok(self.values[&anchor].value.clone())
    }

    fn charge(&mut self, extent: Extent, place: Marker) -> Result<(), YamlProblem> {
        self.copied_bytes += extent.bytes;
        if self.copied_bytes > MAX_COPIED_BYTES {
            return Err(YamlProblem::at(
                place,
                "anchors and aliases repeat too much content",
            ));
        }
        Ok(())
    }
}

impl Extent {
    fn of(value: &Value) -> Self {
        match value {
            Value::String(text) => Extent::leaf(text.len()),
            Value::Array(items) => items
                .iter()
                .fold(Extent::leaf(0), |whole, item| whole.holding(0, item)),
            Value::Object(entries) => entries.iter().fold(Extent::leaf(0), |whole, (key, item)| {
                whole.holding(key.len(), item)
            }),
            _ => Extent::leaf(0),
        }
    }

    fn leaf(text_bytes: usize) -> Self {
        Extent {
            bytes: NODE_BYTES + text_bytes,
            depth: 0,
        }
    }

    fn holding(self, key_bytes: usize, item: &Value) -> Self {
        let inner = Extent::of(item);
        Extent {
            bytes: self.bytes + key_bytes + inner.bytes,
            depth: self.depth.max(inner.depth + 1),
        }
    }
}
