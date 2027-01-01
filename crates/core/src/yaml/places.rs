use std::collections::{HashMap, HashSet};

use saphyr_parser::{Event, Marker, Parser};

use super::Place;

const POINTER_SEPARATOR: char = '/';

pub struct Places {
    found: HashMap<String, Place>,
}

impl Places {
    pub fn find<'p>(text: &str, pointers: impl Iterator<Item = &'p str>) -> Self {
        let wanted: HashSet<&str> = pointers.flat_map(with_ancestors).collect();
        let mut walk = Walk::new(wanted);
        for event in Parser::new_from_str(text) {
            let Ok((event, span)) = event else { break };
            walk.accept(event, span.start);
        }
        Places { found: walk.found }
    }

    pub fn nearest(&self, pointer: &str) -> Place {
        with_ancestors(pointer)
            .find_map(|known| self.found.get(known).copied())
            .unwrap_or_default()
    }
}

pub fn pointer_segment(key: &str) -> String {
    key.replace('~', "~0").replace(POINTER_SEPARATOR, "~1")
}

fn with_ancestors(pointer: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(pointer), |current| {
        current.rfind(POINTER_SEPARATOR).map(|at| &current[..at])
    })
}

enum Level {
    Items { next: usize },
    Entries { open_key: bool },
}

struct Walk<'w> {
    wanted: HashSet<&'w str>,
    found: HashMap<String, Place>,
    pointer: String,
    levels: Vec<Level>,
}

impl<'w> Walk<'w> {
    fn new(wanted: HashSet<&'w str>) -> Self {
        Walk {
            wanted,
            found: HashMap::new(),
            pointer: String::new(),
            levels: Vec::new(),
        }
    }

    fn accept(&mut self, event: Event<'_>, marker: Marker) {
        match event {
            Event::Scalar(text, ..) if self.awaits_key() => self.open_key(&text, marker),
            Event::Alias(_) if self.awaits_key() => self.open_key("", marker),
            Event::Scalar(..) | Event::Alias(_) => {
                self.enter_value(marker);
                self.leave_value();
            }
            Event::SequenceStart(..) => {
                self.enter_value(marker);
                self.levels.push(Level::Items { next: 0 });
            }
            Event::MappingStart(..) => {
                self.enter_value(marker);
                self.levels.push(Level::Entries { open_key: false });
            }
            Event::SequenceEnd | Event::MappingEnd => {
                self.levels.pop();
                self.leave_value();
            }
            _ => {}
        }
    }

    fn awaits_key(&self) -> bool {
        matches!(self.levels.last(), Some(Level::Entries { open_key: false }))
    }

    fn open_key(&mut self, key: &str, marker: Marker) {
        if let Some(Level::Entries { open_key }) = self.levels.last_mut() {
            *open_key = true;
        }
        self.descend(&pointer_segment(key), marker);
    }

    fn enter_value(&mut self, marker: Marker) {
        match self.levels.last() {
            Some(Level::Items { next }) => self.descend(&next.to_string(), marker),
            Some(Level::Entries { .. }) => {}
            None => self.record(marker),
        }
    }

    fn leave_value(&mut self) {
        match self.levels.last_mut() {
            Some(Level::Items { next }) => *next += 1,
            Some(Level::Entries { open_key }) => *open_key = false,
            None => return,
        }
        let parent = self.pointer.rfind(POINTER_SEPARATOR).unwrap_or_default();
        self.pointer.truncate(parent);
    }

    fn descend(&mut self, segment: &str, marker: Marker) {
        self.pointer.push(POINTER_SEPARATOR);
        self.pointer.push_str(segment);
        self.record(marker);
    }

    fn record(&mut self, marker: Marker) {
        if self.wanted.contains(self.pointer.as_str()) {
            self.found
                .entry(self.pointer.clone())
                .or_insert(Place::from(marker));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, Places};

    const TEXT: &str = "info:\n  title: x\npaths:\n  /pets/{id}:\n    get:\n      tags: [a, b]\n      parameters:\n        - name: id\n        - name: q\n";

    fn place(pointer: &str) -> (usize, usize) {
        let Place { line, column } = Places::find(TEXT, std::iter::once(pointer)).nearest(pointer);
        (line, column)
    }

    #[test]
    fn keys_and_items_are_located() {
        assert_eq!(place("/info/title"), (2, 3));
        assert_eq!(place("/paths/~1pets~1{id}/get"), (5, 5));
        assert_eq!(place("/paths/~1pets~1{id}/get/tags/1"), (6, 17));
        assert_eq!(place("/paths/~1pets~1{id}/get/parameters/1/name"), (9, 11));
    }

    #[test]
    fn a_missing_place_falls_back_to_its_nearest_ancestor() {
        assert_eq!(place("/info/version"), (1, 1));
        assert_eq!(place("/servers"), (1, 1));
    }

    #[test]
    fn json_places_are_found_too() {
        let text = "{\n  \"info\": {\n    \"title\": \"x\"\n  }\n}";
        let found = Places::find(text, std::iter::once("/info/title")).nearest("/info/title");
        assert_eq!((found.line, found.column), (3, 5));
    }
}
