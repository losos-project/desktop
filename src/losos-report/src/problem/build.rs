//! Writing a problem's report from what was read about it.

use super::{Evidence, Problem};
use crate::{Limit, LogLines, Report, ReportText, Source, System};

/// The report for `problem` on `system`, from `evidence`.
pub fn build(problem: &Problem, system: &System, evidence: &Evidence) -> Report {
    let unit = evidence.unit.as_ref();
    let result = unit
        .and_then(|u| u.state.iter().find_map(|l| l.strip_prefix("Result=")))
        .unwrap_or("");
    let (title, fingerprint, mut body) = match problem {
        Problem::NotResponding { app, seconds, .. } => {
            let fingerprint = app.fingerprint_in("not responding");
            (
                format!(
                    "{} stopped responding [{fingerprint}]",
                    app.first_line_within(Limit::Subject.chars())
                ),
                fingerprint,
                format!(
                    "A window of **{app}** stopped answering the desktop: the compositor's check \
                     (`xdg_wm_base.ping`) got no reply for {seconds} s.\n\n"
                ),
            )
        }
        Problem::Failed { unit: name, user } => {
            let template = name.unit_template();
            let why = if result.is_empty() { "failed" } else { result };
            let fingerprint = format!("{template} {why}").fingerprint_in("failed");
            let kind = if *user {
                "user service"
            } else {
                "system service"
            };
            (
                format!(
                    "{} failed ({why}) [{fingerprint}]",
                    template.first_line_within(Limit::Subject.chars())
                ),
                fingerprint,
                format!("The {kind} **{name}** failed: `{why}`.\n\n"),
            )
        }
        Problem::Stuck {
            app,
            action,
            seconds,
            ..
        } => {
            let fingerprint = action.fingerprint_in(&format!("stuck {app}"));
            (
                format!(
                    "{}: \"{}\" never finished [{fingerprint}]",
                    app.first_line_within(40),
                    action.first_line_within(48)
                ),
                fingerprint,
                format!(
                    "In **{app}**, \"{action}\" was still running after {seconds} s with no \
                     result.\n\n"
                ),
            )
        }
    };
    let unit_name = unit.map(|u| u.name.as_str()).unwrap_or("");
    let app = match problem {
        Problem::NotResponding { app, .. } | Problem::Stuck { app, .. } => app.as_str(),
        Problem::Failed { .. } => "",
    };
    body.push_str(&system.table(&[("App", app), ("Unit", unit_name)]));

    let mut details = Vec::new();
    if !evidence.threads.is_empty() {
        let lines: Vec<String> = evidence
            .threads
            .iter()
            .map(|t| format!("{:>7} {} {:<16} {}", t.id, t.state, t.name, t.waiting_in))
            .collect();
        details.push((
            format!("Threads ({}): id, state, name, waiting in", lines.len()),
            lines,
        ));
    }
    if let Some(unit) = unit.filter(|u| !u.state.is_empty()) {
        details.push((format!("State of {}", unit.name), unit.state.clone()));
    }
    // The journal last, with whatever room is left: it is the longest.
    let mut remaining = Limit::Body.chars().saturating_sub(body.len() + 600);
    for (summary, lines) in &details {
        let block = lines.details(summary, remaining / 2);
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
