use std::time::Duration;

use eframe::egui::{pos2, Id, Rect, Spinner, Stroke, Ui};
use requestor_core::event_stream::EventLog;

use super::{events, IDLE_TOP_SHARE};
use crate::state::{Action, TabId};

const SENDING_LABEL: &str = "Sending…";
const RECEIVING_LABEL: &str = "Messages received:";
const STARTED_ID: &str = "response-send-started";
const REPAINT: Duration = Duration::from_millis(33);
const NOTICEABLE_SECONDS: f64 = 0.2;
const LINE_WIDTH: f32 = 2.0;
const LINE_SHARE: f32 = 0.25;
const SWEEP_SECONDS: f64 = 1.4;

pub struct Waiting {
    elapsed: f64,
}

impl Waiting {
    pub fn of(ui: &Ui, tab: TabId, job: u64) -> Self {
        let now = ui.input(|input| input.time);
        let key = Id::new((STARTED_ID, tab, job));
        let started = ui.data_mut(|data| *data.get_temp_mut_or_insert_with(key, || now));
        ui.ctx().request_repaint_after(REPAINT);
        Waiting {
            elapsed: (now - started).max(0.0),
        }
    }

    pub fn is_noticeable(&self) -> bool {
        self.elapsed >= NOTICEABLE_SECONDS
    }

    pub fn elapsed_label(&self, ui: &mut Ui) {
        ui.label(format!("{SENDING_LABEL} {:.1} s", self.elapsed));
    }

    pub fn first_response(&self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * IDLE_TOP_SHARE);
            ui.add(Spinner::new());
            self.elapsed_label(ui);
        });
    }

    pub fn receiving(&self, ui: &mut Ui, log: &EventLog, actions: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.add(Spinner::new());
            ui.label(format!(
                "{RECEIVING_LABEL} {} · {:.0} s",
                log.total(),
                self.elapsed
            ));
        });
        ui.separator();
        events::list(ui, Some(log), actions);
    }

    pub fn progress_line(&self, ui: &Ui, edge: Rect) {
        if !self.is_noticeable() {
            return;
        }
        let (from, to) = self.sweep();
        let at = |share: f32| pos2(edge.left() + edge.width() * share, edge.center().y);
        let stroke = Stroke::new(LINE_WIDTH, ui.visuals().hyperlink_color);
        ui.painter().line_segment([at(from), at(to)], stroke);
    }

    fn sweep(&self) -> (f32, f32) {
        let progress = (self.elapsed / SWEEP_SECONDS).fract() as f32;
        let head = progress * (1.0 + LINE_SHARE);
        ((head - LINE_SHARE).max(0.0), head.min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::Waiting;

    #[test]
    fn a_quick_answer_does_not_disturb_the_shown_response() {
        assert!(!Waiting { elapsed: 0.05 }.is_noticeable());
        assert!(Waiting { elapsed: 0.5 }.is_noticeable());
    }

    #[test]
    fn the_progress_line_stays_inside_its_edge() {
        for step in 0..40 {
            let (from, to) = Waiting {
                elapsed: f64::from(step) * 0.1,
            }
            .sweep();
            assert!((0.0..=1.0).contains(&from) && from <= to && to <= 1.0);
        }
    }
}
