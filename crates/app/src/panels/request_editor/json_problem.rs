use eframe::egui::cache::{ComputerMut, FrameCache};
use eframe::egui::{Label, RichText, Ui};
use requestor_core::json_problem::JsonProblem;

type ProblemCache = FrameCache<Option<JsonProblem>, Checker>;

#[derive(Default)]
struct Checker;

impl ComputerMut<&str, Option<JsonProblem>> for Checker {
    fn compute(&mut self, text: &str) -> Option<JsonProblem> {
        JsonProblem::find(text)
    }
}

pub fn show(ui: &mut Ui, text: &str) {
    let problem = ui.memory_mut(|memory| memory.caches.cache::<ProblemCache>().get(text).clone());
    let Some(JsonProblem {
        line,
        column,
        reason,
    }) = problem
    else {
        return;
    };
    let described = format!("Line {line}, column {column}: {reason}");
    let color = ui.visuals().error_fg_color;
    ui.add(Label::new(RichText::new(described).color(color)).truncate());
}
