//! All jobs' results: the Store's file, everything as one file, and a page.

use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path};

use crate::{
    Failure,
    result::{Outcome, Trial},
    store::Store,
};

pub struct Report {
    trials: Vec<Trial>,
}

impl Report {
    /// Every `.json` in a folder, of which there has to be one: the Store
    /// would lose what it knows to an empty report.
    pub fn read(folder: &Path) -> Result<Self, Failure> {
        let mut trials = Vec::new();
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ending| ending == "json") {
                let trial: Trial = serde_json::from_slice(&fs::read(&path)?)?;
                trials.push(trial);
            }
        }
        if trials.is_empty() {
            return Err("there is no result to report".into());
        }
        trials.sort_by(|a, b| a.app().cmp(b.app()));
        Ok(Self { trials })
    }

    pub fn write(&self, out: &Path) -> Result<(), Failure> {
        fs::create_dir_all(out)?;
        fs::write(out.join("results.json"), serde_json::to_vec(&self.trials)?)?;
        fs::write(
            out.join("apps.json"),
            serde_json::to_vec(&Store::of(&self.trials))?,
        )?;
        fs::write(out.join("report.md"), self.page()?)?;
        Ok(())
    }

    fn page(&self) -> Result<String, Failure> {
        let mut by: BTreeMap<Outcome, Vec<&Trial>> = BTreeMap::new();
        for trial in &self.trials {
            by.entry(trial.outcome()).or_default().push(trial);
        }
        let count = |outcome| by.get(&outcome).map_or(0, Vec::len);
        let tested = self.trials.len() - count(Outcome::Untested);
        let mut page = String::new();
        writeln!(
            page,
            "{} of {tested} apps open in the virtual Pixel. {} more could not be tried.\n",
            count(Outcome::Opened),
            count(Outcome::Untested),
        )?;
        for (outcome, trials) in &by {
            writeln!(page, "## {}: {}\n", outcome.words(), trials.len())?;
            writeln!(
                page,
                "| App | Version | The log says |\n| --- | --- | --- |"
            )?;
            for trial in trials {
                let said = if trial.wavers() {
                    "opened at the second try".to_owned()
                } else {
                    Self::said(trial)
                };
                let version = Self::plain(trial.version(), 20);
                writeln!(
                    page,
                    "| {} | {version} | {said} |",
                    Self::plain(trial.app(), 80)
                )?;
            }
            writeln!(page)?;
        }
        Ok(page)
    }

    /// The first thing the log says. That is a stranger's text: no part of
    /// it may be a link, a picture or a cell's end.
    fn said(trial: &Trial) -> String {
        let kept = trial.said().chars().take(160);
        let kept: String = kept
            .filter(|c| !c.is_control() && *c != '`' && *c != '|')
            .collect();
        if kept.is_empty() {
            kept
        } else {
            format!("`{kept}`")
        }
    }

    fn plain(text: &str, most: usize) -> String {
        let kept = text.chars().take(most);
        kept.filter(|c| c.is_alphanumeric() || ".-+_/ ".contains(*c))
            .collect()
    }
}

#[cfg(test)]
mod tests;
