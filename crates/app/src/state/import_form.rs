use super::import_review::ImportReview;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImportForm {
    pub error: Option<String>,
    pub review: Option<ImportReview>,
    job: Option<u64>,
    holds_keyboard: bool,
}

impl ImportForm {
    pub fn claims_keyboard(&mut self) -> bool {
        !std::mem::replace(&mut self.holds_keyboard, true)
    }

    pub fn is_reading(&self) -> bool {
        self.job.is_some()
    }

    pub fn start_reading(&mut self, job: u64) {
        self.start_over();
        self.job = Some(job);
    }

    pub fn finish_reading(&mut self, job: u64) -> bool {
        let current = self.job == Some(job);
        if current {
            self.job = None;
        }
        current
    }

    pub fn offer(&mut self, review: ImportReview) {
        self.start_over();
        self.review = Some(review);
    }

    pub fn reject(&mut self, reason: String) {
        self.start_over();
        self.error = Some(reason);
    }

    pub fn start_over(&mut self) {
        self.error = None;
        self.review = None;
        self.job = None;
    }
}
