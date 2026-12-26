//! Writing a problem's report from what was read about it.

use super::{Evidence, Problem};
use crate::{Limit, LogLines, Report, ReportText, Source, System};

/// The report for `problem` on `system`, from `evidence`.
#[must_use]
pub fn build(problem: &Problem, system: &System, evidence: &Evidence) -> Report {
    let Opening {
        title,
        fingerprint,
        mut body,
    } = problem.opening(evidence.result());
    let unit_name = evidence.unit.as_ref().map_or("", |u| u.name.as_str());
    let app = match problem {
        Problem::NotResponding { app, .. } | Problem::Stuck { app, .. } => app.as_str(),
        Problem::Failed { .. } => "",
    };
    body.push_str(&system.table(&[("App", app), ("Unit", unit_name)]));

    // The journal last, with whatever room is left: it is the longest.
    let mut remaining = Limit::Body.chars().saturating_sub(body.len() + 600);
    for (summary, lines) in evidence.details() {
        let block = lines.details(&summary, remaining / 2);
        remaining = remaining.saturating_sub(block.len());
        body.push_str(&block);
    }
    let from = if unit_name.is_empty() {
        "the process"
    } else {
        unit_name
    };
    body.push_str(&evidence.journal.details(
        &format!(
            "Journal of {from} from this boot ({})",
            evidence.journal.counted()
        ),
        remaining,
    ));
    body.push_str(&Source::Desktop.footer(&fingerprint, "problem"));
    Report {
        // What names a file, an address or a key is as private in the title
        // as in the body, and the title goes to the issue list.
        title: title.redacted(&[]),
        body: body.redacted(&[]),
        fingerprint,
    }
}

/// How a report starts, which is what differs between the kinds of problem.
struct Opening {
    title: String,
    fingerprint: String,
    /// The body's first paragraph.
    body: String,
}

impl Problem {
    /// How this problem's report starts; `result` is what systemd says of
    /// how its unit ended, or empty.
    fn opening(&self, result: &str) -> Opening {
        match self {
            Self::NotResponding { app, seconds, .. } => {
                let fingerprint = app.fingerprint_in("not responding");
                Opening {
                    title: format!(
                        "{} stopped responding [{fingerprint}]",
                        app.first_line_within(Limit::Subject.chars())
                    ),
                    body: format!(
                        "A window of **{app}** stopped answering the desktop: the compositor's \
                         check (`xdg_wm_base.ping`) got no reply for {seconds} s.\n\n"
                    ),
                    fingerprint,
                }
            }
            Self::Failed { unit, user } => {
                let template = unit.unit_template();
                let why = if result.is_empty() { "failed" } else { result };
                let fingerprint = format!("{template} {why}").fingerprint_in("failed");
                let kind = if *user {
                    "user service"
                } else {
                    "system service"
                };
                Opening {
                    title: format!(
                        "{} failed ({why}) [{fingerprint}]",
                        template.first_line_within(Limit::Subject.chars())
                    ),
                    body: format!("The {kind} **{unit}** failed: `{why}`.\n\n"),
                    fingerprint,
                }
            }
            Self::Stuck {
                app,
                action,
                seconds,
                ..
            } => {
                let fingerprint = action.fingerprint_in(&format!("stuck {app}"));
                Opening {
                    title: format!(
                        "{}: \"{}\" never finished [{fingerprint}]",
                        app.first_line_within(40),
                        action.first_line_within(48)
                    ),
                    body: format!(
                        "In **{app}**, \"{action}\" was still running after {seconds} s with no \
                         result.\n\n"
                    ),
                    fingerprint,
                }
            }
        }
    }
}

impl Evidence {
    /// What systemd says of how the unit ended, or nothing.
    fn result(&self) -> &str {
        self.unit
            .iter()
            .flat_map(|unit| &unit.state)
            .find_map(|line| line.strip_prefix("Result="))
            .unwrap_or("")
    }

    /// The threads and the unit's state, each with its heading, where there
    /// are any.
    fn details(&self) -> Vec<(String, Vec<String>)> {
        let mut details = Vec::new();
        if !self.threads.is_empty() {
            let lines: Vec<String> = self
                .threads
                .iter()
                .map(|t| format!("{:>7} {} {:<16} {}", t.id, t.state, t.name, t.waiting_in))
                .collect();
            details.push((
                format!("Threads ({}): id, state, name, waiting in", lines.len()),
                lines,
            ));
        }
        if let Some(unit) = self.unit.as_ref().filter(|u| !u.state.is_empty()) {
            details.push((format!("State of {}", unit.name), unit.state.clone()));
        }
        details
    }
}
