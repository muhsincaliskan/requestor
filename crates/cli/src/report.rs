use requestor_core::grpc::GrpcStatus;
use requestor_core::prepared::PreparedRequest;
use requestor_core::response::HttpResponse;
use requestor_core::script::CheckOutcome;
use requestor_core::secret::Redactor;

use crate::json::JsonLine;

const UNKNOWN: &str = "-";
const PASSED_MARK: &str = "  ✓ ";
const FAILED_MARK: &str = "  ✗ ";

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Responded {
        status: u16,
        is_error: bool,
        elapsed_ms: u128,
        bytes: usize,
        grpc: Option<GrpcStatus>,
    },
    Failed(String),
    Skipped(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestLine {
    method: String,
    url: String,
}

impl RequestLine {
    pub fn from(request: &PreparedRequest, redactor: &Redactor) -> Self {
        RequestLine {
            method: request.method.as_str().to_string(),
            url: redactor.redact_url(&request.url),
        }
    }

    fn unknown() -> Self {
        RequestLine {
            method: UNKNOWN.to_string(),
            url: UNKNOWN.to_string(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct RequestReport {
    name: String,
    line: RequestLine,
    outcome: Outcome,
    checks: Vec<CheckOutcome>,
}

impl RequestReport {
    pub fn from_response(name: &str, line: &RequestLine, response: &HttpResponse) -> Self {
        RequestReport {
            name: name.to_string(),
            line: line.clone(),
            outcome: Outcome::Responded {
                status: response.status,
                is_error: response.is_client_or_server_error(),
                elapsed_ms: response.elapsed.as_millis(),
                bytes: response.body.len(),
                grpc: response.grpc_status(),
            },
            checks: Vec::new(),
        }
    }

    pub fn with_checks(mut self, checks: Vec<CheckOutcome>) -> Self {
        self.checks = checks;
        self
    }

    pub fn redacted(mut self, redactor: &Redactor) -> Self {
        if let Outcome::Responded {
            grpc: Some(status), ..
        } = &mut self.outcome
        {
            status.message = redactor.redact_text(&status.message);
        }
        self
    }

    pub fn failed(name: &str, line: Option<&RequestLine>, reason: impl ToString) -> Self {
        RequestReport {
            name: name.to_string(),
            line: line.cloned().unwrap_or_else(RequestLine::unknown),
            outcome: Outcome::Failed(reason.to_string()),
            checks: Vec::new(),
        }
    }

    pub fn skipped(name: &str, reason: impl ToString) -> Self {
        RequestReport {
            outcome: Outcome::Skipped(reason.to_string()),
            ..RequestReport::failed(name, None, "")
        }
    }

    pub fn is_success(&self) -> bool {
        let acceptable = matches!(
            self.outcome,
            Outcome::Responded {
                is_error: false,
                ..
            } | Outcome::Skipped(_)
        );
        acceptable && self.checks.iter().all(CheckOutcome::passed)
    }

    fn check_lines(&self) -> String {
        self.checks
            .iter()
            .map(|check| match &check.failure {
                None => format!("\n{PASSED_MARK}{}", check.title),
                Some(failure) => format!("\n{FAILED_MARK}{}: {failure}", check.title),
            })
            .collect()
    }

    fn failed_checks(&self) -> Vec<String> {
        self.checks
            .iter()
            .filter_map(|check| {
                let failure = check.failure.as_ref()?;
                Some(format!("{}: {failure}", check.title))
            })
            .collect()
    }

    pub fn to_text(&self) -> String {
        let head = format!("{}: {} {}", self.name, self.line.method, self.line.url);
        match &self.outcome {
            Outcome::Responded {
                status,
                elapsed_ms,
                bytes,
                grpc,
                ..
            } => format!(
                "{head} -> {status}{} {elapsed_ms} ms {bytes} B{}",
                grpc_suffix(grpc.as_ref()),
                self.check_lines()
            ),
            Outcome::Failed(reason) => format!("{head} -> FAILED {reason}"),
            Outcome::Skipped(reason) => format!("{}: SKIPPED {reason}", self.name),
        }
    }

    pub fn to_json(&self) -> String {
        let line = JsonLine::new()
            .text("name", &self.name)
            .text("method", &self.line.method)
            .text("url", &self.line.url)
            .raw("ok", self.is_success());
        let line = match &self.outcome {
            Outcome::Responded {
                status,
                elapsed_ms,
                bytes,
                grpc,
                ..
            } => {
                let line = line
                    .raw("status", status)
                    .raw("elapsed_ms", elapsed_ms)
                    .raw("bytes", bytes);
                match grpc {
                    Some(grpc) => line
                        .raw("grpc_status", grpc.code)
                        .text("grpc_message", &grpc.message),
                    None => line,
                }
            }
            Outcome::Failed(reason) => line.text("error", reason),
            Outcome::Skipped(reason) => line.raw("skipped", true).text("reason", reason),
        };
        if self.checks.is_empty() {
            return line.render();
        }
        let failed = self.failed_checks();
        line.raw("checks_passed", self.checks.len() - failed.len())
            .texts("checks_failed", &failed)
            .render()
    }
}

fn grpc_suffix(status: Option<&GrpcStatus>) -> String {
    status.map_or_else(String::new, |status| format!(" gRPC {}", status.summary()))
}

#[cfg(test)]
mod tests;
