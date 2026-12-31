//! All jobs' results, as one file and as a page.

use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path};

use crate::{
    Failure,
    result::{Trial, Verdict},
    store::Store,
    way::Way,
};

pub struct Report {
    trials: Vec<Trial>,
}

impl Report {
    /// Every `<app>.json` in a folder.
    pub fn read(folder: &Path) -> Result<Self, Failure> {
        let mut trials = Vec::new();
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let trial: Trial = serde_json::from_slice(&fs::read(&path)?)?;
                // It ends up in pull requests and in the Store's file.
                if !trial.app().is_named() {
                    return Err(format!("{} is of no app", path.display()).into());
                }
                trials.push(trial);
            }
        }
        trials.sort_by(|a, b| (a.verdict(), a.app().id()).cmp(&(b.verdict(), b.app().id())));
        Ok(Self { trials })
    }

    pub fn write(&self, out: &Path) -> Result<(), Failure> {
        fs::create_dir_all(out)?;
        fs::write(out.join("results.json"), serde_json::to_vec(&self.trials)?)?;
        let store = serde_json::to_vec(&Store::of(&self.trials))?;
        fs::write(out.join("apps.json"), store)?;
        fs::write(out.join("report.md"), self.page()?)?;
        Ok(())
    }

    fn page(&self) -> Result<String, Failure> {
        let mut page = String::new();
        let count = self.trials.len().max(1);
        let works = self.count(|v| *v == Verdict::Works);
        let ours = self.count(|v| matches!(v, Verdict::Ours(_)));
        let seconds: u64 = self.trials.iter().map(Trial::seconds).sum();
        let install: u64 = self.trials.iter().map(Trial::install_seconds).sum();
        writeln!(
            page,
            "{works} of {count} apps open as LosOS opens them. {ours} open without LosOS alone.\n\n\
             An app took {} s to install and {} s to open, on average.\n",
            install / count as u64,
            seconds / count as u64,
        )?;
        for (cause, trials) in self.causes() {
            writeln!(page, "## {cause}: {}\n", trials.len())?;
            writeln!(page, "| App | Version | As LosOS opens it | It says |")?;
            writeln!(page, "| --- | --- | --- | --- |")?;
            for trial in trials {
                let said = Self::said(trial);
                let App { id, version } = App::of(trial);
                let came = trial.first().words();
                writeln!(page, "| {id} | {version} | {came} | {said} |")?;
            }
            writeln!(page)?;
        }
        Ok(page)
    }

    fn count(&self, is: impl Fn(&Verdict) -> bool) -> usize {
        self.trials.iter().filter(|t| is(t.verdict())).count()
    }

    /// The apps that need a look, by what their problem is with.
    fn causes(&self) -> BTreeMap<String, Vec<&Trial>> {
        let mut causes: BTreeMap<String, Vec<&Trial>> = BTreeMap::new();
        for trial in &self.trials {
            let cause = match trial.verdict() {
                Verdict::Works if trial.wavers() => "Opened at the second try".to_owned(),
                Verdict::Works => continue,
                Verdict::Ours(parts) if parts.is_empty() => {
                    "Problem with several parts at once".to_owned()
                }
                Verdict::Ours(parts) => {
                    let names: Vec<_> = parts.iter().map(|part| part.name()).collect();
                    format!("Problem with: {}", names.join(", "))
                }
                Verdict::Untested => {
                    "Not tested, as they don't open without LosOS either".to_owned()
                }
                Verdict::NotInstalled(_) => "Not installed".to_owned(),
            };
            causes.entry(cause).or_default().push(trial);
        }
        causes
    }

    /// The last line it printed. That is a stranger's text: no part of it
    /// may be a link, a picture or a cell's end.
    fn said(trial: &Trial) -> String {
        let opening = trial.seen(Way::Ours).next();
        let line = match trial.verdict() {
            Verdict::NotInstalled(why) => Some(why),
            _ => opening.and_then(|opening| opening.seen().said().last()),
        };
        let kept = line.map_or("", String::as_str).chars().take(120);
        let kept: String = kept
            .filter(|c| !c.is_control() && *c != '`' && *c != '|')
            .collect();
        if kept.is_empty() {
            kept
        } else {
            format!("`{kept}`")
        }
    }
}

/// An app's name and version for a table.
struct App<'a> {
    id: &'a str,
    version: String,
}

impl<'a> App<'a> {
    fn of(trial: &'a Trial) -> Self {
        let kept = trial.app().version().chars().take(20);
        Self {
            id: trial.app().id(),
            version: kept
                .filter(|c| c.is_alphanumeric() || ".-+_ ".contains(*c))
                .collect(),
        }
    }
}
