use std::fmt;
use std::time::Duration;

use super::step::{PreparedStep, StepFailure};
use super::{RunnableRequest, Variable};
use crate::environment::Environment;
use crate::prepared::PreparedRequest;
use crate::response::{HttpResponse, StatusClass};
use crate::script::{BeforeRun, Script, ScriptContext, ScriptReport, UnconvertedGuards};
use crate::secret::Redactor;
use crate::settings::RequestSettings;
use crate::transport::HttpTransport;
use crate::variables::VariableScope;

#[derive(Debug, Clone, PartialEq)]
pub struct RunStepResult {
    pub iteration: u32,
    pub name: String,
    pub method: String,
    pub status: Option<u16>,
    pub elapsed: Duration,
    pub checks_passed: usize,
    pub checks_total: usize,
    pub error: Option<String>,
    pub skipped: bool,
}

pub struct RunStepOutcome {
    pub result: RunStepResult,
    pub report: ScriptReport,
}

impl fmt::Debug for RunStepOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RunStepOutcome")
            .field("result", &self.result)
            .field("write_count", &self.report.writes.len())
            .finish()
    }
}

pub struct RunSession {
    collection_variables: Option<Vec<Variable>>,
    environment: Option<Environment>,
    settings: RequestSettings,
    extra_variables: Vec<(String, String)>,
}

impl RunStepResult {
    pub fn is_success(&self) -> bool {
        self.error.is_none()
            && self
                .status
                .is_some_and(|status| !StatusClass::of(status).is_error())
            && self.checks_passed == self.checks_total
    }

    fn responded(
        iteration: u32,
        runnable: &RunnableRequest,
        response: &HttpResponse,
        report: &ScriptReport,
        refusal: Option<String>,
    ) -> Self {
        RunStepResult {
            iteration,
            name: runnable.qualified_name(),
            method: runnable.request.method_name().to_string(),
            status: Some(response.status),
            elapsed: response.elapsed,
            checks_passed: report.passed_count(),
            checks_total: report.checks.len(),
            error: refusal,
            skipped: false,
        }
    }

    fn not_answered(iteration: u32, runnable: &RunnableRequest, failure: &StepFailure) -> Self {
        RunStepResult {
            iteration,
            name: runnable.qualified_name(),
            method: runnable.request.method_name().to_string(),
            status: None,
            elapsed: Duration::ZERO,
            checks_passed: 0,
            checks_total: 0,
            error: Some(failure.reason.clone()),
            skipped: failure.skipped,
        }
    }
}

impl RunSession {
    pub fn new(
        collection_variables: Option<Vec<Variable>>,
        environment: Option<Environment>,
        settings: RequestSettings,
    ) -> Self {
        RunSession {
            collection_variables,
            environment,
            settings,
            extra_variables: Vec::new(),
        }
    }

    pub fn with_variables(mut self, extra_variables: Vec<(String, String)>) -> Self {
        self.extra_variables = extra_variables;
        self
    }

    pub fn prepare(&mut self, runnable: &RunnableRequest) -> Result<PreparedStep, StepFailure> {
        let BeforeRun { report, verdict } = runnable
            .scripts
            .run_before(UnconvertedGuards::Hold, |script, locals| {
                self.run_script(script, runnable, locals, None)
            });
        let scope = self.scope(runnable, &report.request_variables());
        let redactor = Redactor::for_request(&scope, runnable.request.auth.as_ref());
        if let Some(reason) = verdict.reason() {
            return Err(StepFailure {
                reason: redactor.redact_text(&reason),
                report,
                skipped: verdict.is_skip(),
            });
        }
        let request = match PreparedRequest::from_request(&runnable.request, &scope, &self.settings)
        {
            Ok(request) => request,
            Err(error) => {
                let reason = redactor.redact_text(&error.to_string());
                return Err(StepFailure::new(reason, report));
            }
        };
        Ok(PreparedStep {
            request,
            redactor,
            report,
        })
    }

    pub fn send(
        &mut self,
        runnable: &RunnableRequest,
        step: PreparedStep,
        transport: &dyn HttpTransport,
    ) -> Result<(HttpResponse, ScriptReport), StepFailure> {
        let PreparedStep {
            request,
            redactor,
            report,
        } = step;
        let response = match transport.send(request) {
            Ok(response) => response,
            Err(error) => {
                let reason = redactor.redact_text(&error.to_string());
                return Err(StepFailure::new(reason, report));
            }
        };
        let report = runnable.scripts.run_after(report, |script, locals| {
            self.run_script(script, runnable, locals, Some(&response))
        });
        Ok((response, report))
    }

    fn run_script(
        &mut self,
        script: &Script,
        runnable: &RunnableRequest,
        locals: &[(String, String)],
        response: Option<&HttpResponse>,
    ) -> ScriptReport {
        let scope = self.scope(runnable, locals);
        let report = script.run(&ScriptContext {
            response,
            variables: &scope,
        });
        report.apply(self.environment.as_mut(), &mut self.collection_variables);
        report
    }

    fn scope(&self, runnable: &RunnableRequest, locals: &[(String, String)]) -> VariableScope {
        VariableScope::layered(
            self.collection_variables.as_deref().unwrap_or_default(),
            &runnable.variables,
            self.environment.as_ref(),
            &self.extra_variables,
        )
        .with_request_variables(locals)
    }

    pub fn run_one(
        &mut self,
        iteration: u32,
        runnable: &RunnableRequest,
        transport: &dyn HttpTransport,
    ) -> RunStepOutcome {
        let outcome = self.prepare(runnable).and_then(|step| {
            let redactor = step.redactor.clone();
            let (response, report) = self.send(runnable, step, transport)?;
            let refusal = response
                .grpc_failure()
                .map(|status| redactor.redact_text(&status.summary()));
            Ok((response, report, refusal))
        });
        match outcome {
            Ok((response, report, refusal)) => RunStepOutcome {
                result: RunStepResult::responded(iteration, runnable, &response, &report, refusal),
                report,
            },
            Err(failure) => RunStepOutcome {
                result: RunStepResult::not_answered(iteration, runnable, &failure),
                report: failure.report,
            },
        }
    }
}
