use serde_json::Map;

use super::{Phase, Script, Unconverted, UnconvertedLine};
use crate::collection::{Event, Script as EventScript};
use crate::text::StringOrList;

const PRE_REQUEST_LISTEN: &str = "prerequest";
const TEST_LISTEN: &str = "test";
const SCRIPT_KIND: &str = "text/javascript";
const STOPPING_WORDS: [&str; 3] = ["skipRequest", "throw", "expect"];
const TURNED_OFF: &str = "this script is turned off in Postman";

#[derive(Debug, Clone, PartialEq)]
pub enum StoredScript {
    Converted(Script),
    Unconverted {
        javascript: Vec<String>,
        problems: Unconverted,
        turned_off: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RequestScripts {
    pub before: StoredScript,
    pub after: StoredScript,
}

impl Default for StoredScript {
    fn default() -> Self {
        StoredScript::Converted(Script::default())
    }
}

impl Phase {
    pub fn listen(self) -> &'static str {
        match self {
            Phase::BeforeRequest => PRE_REQUEST_LISTEN,
            Phase::AfterResponse => TEST_LISTEN,
        }
    }
}

impl RequestScripts {
    pub fn of_events(events: Option<&Vec<Event>>) -> Self {
        RequestScripts {
            before: StoredScript::of_events(events, Phase::BeforeRequest),
            after: StoredScript::of_events(events, Phase::AfterResponse),
        }
    }
}

impl RequestScripts {
    pub fn of_phase(&self, phase: Phase) -> &StoredScript {
        match phase {
            Phase::BeforeRequest => &self.before,
            Phase::AfterResponse => &self.after,
        }
    }
}

impl StoredScript {
    pub fn of_events(events: Option<&Vec<Event>>, phase: Phase) -> Self {
        let of_phase = || {
            events
                .into_iter()
                .flatten()
                .filter(|event| event.listen == phase.listen())
        };
        let Some(event) = of_phase()
            .find(|event| event.is_enabled())
            .or_else(|| of_phase().next())
        else {
            return StoredScript::default();
        };
        let javascript = event
            .script
            .as_ref()
            .and_then(|script| script.exec.as_ref())
            .map(StringOrList::items)
            .unwrap_or_default()
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        if !event.is_enabled() {
            return StoredScript::turned_off(javascript);
        }
        match Script::from_javascript(&javascript, phase) {
            Ok(script) => StoredScript::Converted(script),
            Err(problems) => StoredScript::Unconverted {
                javascript,
                problems,
                turned_off: false,
            },
        }
    }

    fn turned_off(javascript: Vec<String>) -> Self {
        StoredScript::Unconverted {
            javascript,
            problems: Unconverted {
                lines: vec![UnconvertedLine {
                    line: 1,
                    text: String::new(),
                    reason: TURNED_OFF.to_string(),
                }],
            },
            turned_off: true,
        }
    }

    pub fn runnable(&self) -> Option<&Script> {
        match self {
            StoredScript::Converted(script) if !script.is_empty() => Some(script),
            _ => None,
        }
    }

    pub fn problems(&self) -> Option<&Unconverted> {
        match self {
            StoredScript::Converted(_) => None,
            StoredScript::Unconverted { problems, .. } => Some(problems),
        }
    }

    pub fn may_stop_request(&self) -> bool {
        match self {
            StoredScript::Converted(script) => script.can_stop(),
            StoredScript::Unconverted {
                javascript,
                turned_off: false,
                ..
            } => javascript.iter().any(|line| can_stop(line)),
            _ => false,
        }
    }

    pub fn is_left_out(&self) -> bool {
        matches!(
            self,
            StoredScript::Unconverted {
                turned_off: false,
                ..
            }
        )
    }

    pub fn javascript(&self) -> Vec<String> {
        match self {
            StoredScript::Converted(script) => script.javascript_lines(),
            StoredScript::Unconverted { javascript, .. } => javascript.clone(),
        }
    }
}

impl Script {
    pub fn write_into(&self, events: &mut Option<Vec<Event>>, phase: Phase) {
        let listen = phase.listen();
        let list = events.get_or_insert_with(Vec::new);
        if self.is_empty() {
            list.retain(|event| event.listen != listen);
        } else {
            let exec = Some(StringOrList::List(self.javascript_lines()));
            match list.iter_mut().find(|event| event.listen == listen) {
                Some(event) => {
                    event.script.get_or_insert_with(empty_script).exec = exec;
                    event.disabled = None;
                }
                None => list.push(new_event(listen, exec)),
            }
        }
        if list.is_empty() {
            *events = None;
        }
    }
}

fn can_stop(line: &str) -> bool {
    line.split(|character: char| !character.is_alphanumeric())
        .any(|word| STOPPING_WORDS.contains(&word))
}

fn empty_script() -> EventScript {
    EventScript {
        id: None,
        kind: Some(SCRIPT_KIND.to_string()),
        exec: None,
        src: None,
        name: None,
        extra: Map::new(),
    }
}

fn new_event(listen: &str, exec: Option<StringOrList>) -> Event {
    Event {
        id: None,
        listen: listen.to_string(),
        script: Some(EventScript {
            exec,
            ..empty_script()
        }),
        disabled: None,
        extra: Map::new(),
    }
}
