use crate::prepared::PreparedRequest;
use crate::script::ScriptReport;
use crate::secret::Redactor;

pub struct PreparedStep {
    pub request: PreparedRequest,
    pub redactor: Redactor,
    pub report: ScriptReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepFailure {
    pub reason: String,
    pub report: ScriptReport,
    pub skipped: bool,
}

impl StepFailure {
    pub fn new(reason: String, report: ScriptReport) -> Self {
        StepFailure {
            reason,
            report,
            skipped: false,
        }
    }
}
