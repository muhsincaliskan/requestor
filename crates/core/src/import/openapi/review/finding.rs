use super::DocumentProblem;
use crate::yaml::Places;

const MAX_PROBLEMS: usize = 200;

#[derive(Default)]
pub struct Findings {
    entries: Vec<Finding>,
}

struct Finding {
    pointer: String,
    message: String,
}

impl Findings {
    pub fn add(&mut self, pointer: impl Into<String>, message: impl Into<String>) {
        if self.entries.len() < MAX_PROBLEMS {
            self.entries.push(Finding {
                pointer: pointer.into(),
                message: message.into(),
            });
        }
    }

    pub fn pointers(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|finding| finding.pointer.as_str())
    }

    pub fn into_problems(self, places: &Places) -> Vec<DocumentProblem> {
        let mut problems: Vec<DocumentProblem> = self
            .entries
            .into_iter()
            .map(|finding| DocumentProblem {
                place: places.nearest(&finding.pointer),
                message: finding.message,
            })
            .collect();
        problems.sort_by_key(|problem| problem.place.line);
        problems
    }
}
