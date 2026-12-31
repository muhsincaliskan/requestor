use std::fmt;

use super::{Phase, RequestScripts, Script, ScriptReport, StoredScript, Unconverted};

const NOT_SENT: &str =
    "Not sent: Requestor cannot convert a script that can decide whether this request is sent: ";

type Locals = [(String, String)];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ScriptOwner {
    Collection(String),
    Folder(String),
    Request,
}

#[derive(Debug, Clone, PartialEq)]
struct ScriptLevel {
    owner: ScriptOwner,
    scripts: RequestScripts,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScriptChain {
    levels: Vec<ScriptLevel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnconvertedGuards {
    #[default]
    Hold,
    Ignore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldScript {
    pub owner: ScriptOwner,
    pub lines: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Send,
    Skipped(ScriptOwner),
    Failed { by: ScriptOwner, message: String },
    Held(Vec<HeldScript>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeforeRun {
    pub report: ScriptReport,
    pub verdict: Verdict,
}

impl ScriptChain {
    pub fn push(&mut self, owner: ScriptOwner, scripts: RequestScripts) {
        if scripts != RequestScripts::default() {
            self.levels.push(ScriptLevel { owner, scripts });
        }
    }

    pub fn with(mut self, owner: ScriptOwner, scripts: RequestScripts) -> Self {
        self.push(owner, scripts);
        self
    }

    pub fn unconverted(&self, phase: Phase) -> impl Iterator<Item = (&ScriptOwner, &Unconverted)> {
        self.of_phase(phase)
            .filter_map(|(owner, stored)| Some((owner, stored.problems()?)))
    }

    pub fn run_before(
        &self,
        guards: UnconvertedGuards,
        mut run: impl FnMut(&Script, &Locals) -> ScriptReport,
    ) -> BeforeRun {
        let mut report = ScriptReport::default();
        let held = match guards {
            UnconvertedGuards::Hold => self.held_scripts(),
            UnconvertedGuards::Ignore => Vec::new(),
        };
        for (owner, stored) in self.of_phase(Phase::BeforeRequest) {
            if let Some(script) = stored.runnable() {
                let locals = report.request_variables();
                report.absorb(run(script, &locals));
            }
            let verdict = Verdict::after(owner, &report, &held);
            if verdict != Verdict::Send {
                return BeforeRun { report, verdict };
            }
        }
        BeforeRun {
            report,
            verdict: Verdict::Send,
        }
    }

    pub fn run_after(
        &self,
        before: ScriptReport,
        mut run: impl FnMut(&Script, &Locals) -> ScriptReport,
    ) -> ScriptReport {
        self.of_phase(Phase::AfterResponse)
            .filter_map(|(_, stored)| stored.runnable())
            .fold(before, |mut report, script| {
                let locals = report.request_variables();
                report.absorb(run(script, &locals));
                report
            })
    }

    fn held_scripts(&self) -> Vec<HeldScript> {
        let scripts: Vec<_> = self.of_phase(Phase::BeforeRequest).collect();
        scripts
            .iter()
            .enumerate()
            .filter(|(index, (_, stored))| {
                stored.is_left_out()
                    && scripts[*index..]
                        .iter()
                        .any(|(_, later)| later.may_stop_request())
            })
            .filter_map(|(_, (owner, stored))| {
                Some(HeldScript {
                    owner: (*owner).clone(),
                    lines: stored.problems()?.line_numbers(),
                })
            })
            .collect()
    }

    fn of_phase(&self, phase: Phase) -> impl Iterator<Item = (&ScriptOwner, &StoredScript)> {
        self.levels
            .iter()
            .map(move |level| (&level.owner, level.scripts.of_phase(phase)))
    }
}

impl Verdict {
    fn after(owner: &ScriptOwner, report: &ScriptReport, held: &[HeldScript]) -> Self {
        let by = owner.clone();
        if report.skipped {
            return Verdict::Skipped(by);
        }
        if let Some(message) = report.failure.clone() {
            return Verdict::Failed { by, message };
        }
        if held.iter().any(|script| script.owner == *owner) {
            return Verdict::Held(held.to_vec());
        }
        Verdict::Send
    }

    pub fn reason(&self) -> Option<String> {
        match self {
            Verdict::Send => None,
            Verdict::Skipped(by) => Some(format!("Skipped by the before request script{by}")),
            Verdict::Failed { by, message } => {
                Some(format!("Before request script{by} stopped: {message}"))
            }
            Verdict::Held(scripts) => {
                let scripts: Vec<String> = scripts.iter().map(HeldScript::text).collect();
                Some(format!("{NOT_SENT}{}", scripts.join(", ")))
            }
        }
    }

    pub fn is_skip(&self) -> bool {
        matches!(self, Verdict::Skipped(_))
    }
}

impl HeldScript {
    fn text(&self) -> String {
        format!(
            "before request script{} (lines: {})",
            self.owner, self.lines
        )
    }
}

impl fmt::Display for ScriptOwner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptOwner::Collection(name) => write!(formatter, " of collection \"{name}\""),
            ScriptOwner::Folder(name) => write!(formatter, " of folder \"{name}\""),
            ScriptOwner::Request => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
