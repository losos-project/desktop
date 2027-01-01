//! What the check found, for people.

use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path};

use miette::{IntoDiagnostic as _, Result, bail};
use serde::Serialize;

use crate::{
    app::App,
    exceptions::Exceptions,
    judge::Preload,
    plan::Plan,
    scan::Scan,
    verdict::{Unprotected, Verdict},
};

/// Every app's verdict.
#[derive(Default, Serialize)]
pub struct Report {
    verdicts: Vec<Verdict>,
    /// The apps without facts: they did not install.
    unread: Vec<String>,
}

impl Report {
    /// Judges the facts of every app in the plan, except where LosOS leaves
    /// the allocator out.
    pub fn judge(
        plan: &Plan,
        preload: &Path,
        facts: &Path,
        exceptions: &Exceptions,
    ) -> Result<Self> {
        let preload = Preload::read(preload)?;
        let facts = Scan::new(facts)?;
        let mut report = Self::default();
        for app in plan.apps() {
            let Some(found) = facts.known(app) else {
                let unread = format!("{} ({})", app.name(), app.remote());
                report.unread.push(unread);
                continue;
            };
            let verdict = if exceptions.leave_out(app.remote(), app.name()) {
                Verdict::left_out(&found)
            } else {
                preload.judge(&found)
            };
            report.verdicts.push(verdict.from(app.remote()));
        }
        Ok(report)
    }

    /// Judges apps from the folders they are deployed in, and prints that.
    pub fn look(preload: &Path, folders: &[&str]) -> Result<()> {
        let preload = Preload::read(preload)?;
        let mut report = Self::default();
        for folder in folders {
            let app = App::read(folder, "", Path::new(folder))?;
            report.verdicts.push(preload.judge(&app));
        }
        println!("{}", report.markdown());
        report.result()
    }

    /// Prints the report, writes the verdicts, and fails when an app would
    /// break, or when too few were read to say so.
    pub fn publish(&self, out: &Path) -> Result<()> {
        fs::write(out, serde_json::to_vec(self).into_diagnostic()?).into_diagnostic()?;
        println!("{}", self.markdown());
        self.result()
    }

    fn result(&self) -> Result<()> {
        let broken = self.broken().count();
        if broken > 0 {
            bail!("the preloaded allocator would break {broken} apps");
        }
        if self.unread.len() * 20 > self.verdicts.len() {
            bail!("{} apps were not read, over 5%", self.unread.len());
        }
        Ok(())
    }

    fn broken(&self) -> impl Iterator<Item = &Verdict> {
        self.verdicts
            .iter()
            .filter(|verdict| !verdict.problems().is_empty())
    }

    fn markdown(&self) -> String {
        let mut text = format!(
            "## Apps on the hardened runtime\n\n{} apps read, {} would break, {} not read.\n",
            self.verdicts.len(),
            self.broken().count(),
            self.unread.len(),
        );
        for verdict in self.broken() {
            let _ = write!(text, "\n- **{}** ({})\n", verdict.name(), verdict.runtime());
            for problem in verdict.problems().iter().take(5) {
                let _ = writeln!(text, "  - {}", problem.reason());
            }
        }
        let mut reasons: BTreeMap<Unprotected, usize> = BTreeMap::new();
        for reason in self.verdicts.iter().flat_map(Verdict::unprotected) {
            *reasons.entry(*reason).or_default() += 1;
        }
        text.push_str("\n| Not protected, or not all of it: the app | Apps |\n| --- | --- |\n");
        for (reason, count) in reasons {
            let _ = writeln!(text, "| {} | {count} |", reason.reason());
        }
        if !self.unread.is_empty() {
            let _ = write!(text, "\n<details><summary>Not read</summary>\n\n");
            for name in &self.unread {
                let _ = writeln!(text, "- {name}");
            }
            text.push_str("\n</details>\n");
        }
        text
    }
}
