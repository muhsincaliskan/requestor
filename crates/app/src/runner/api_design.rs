use std::thread;

use eframe::egui::Context;
use requestor_core::import::openapi::review::DocumentReview;

use super::Runner;
use crate::state::DesignAction;

const REVIEW_WORKER_NAME: &str = "requestor-openapi-review";

impl Runner {
    pub fn review_design(&self, revision: u64, text: String, wake: &Context) {
        let report = self.report.clone();
        let wake = wake.clone();
        thread::Builder::new()
            .name(REVIEW_WORKER_NAME.to_string())
            .spawn(move || {
                let review = DocumentReview::of(&text);
                let reviewed = DesignAction::Reviewed { revision, review };
                if report.send(reviewed.into()).is_ok() {
                    wake.request_repaint();
                }
            })
            .ok();
    }
}
