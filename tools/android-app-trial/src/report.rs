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
    /// Every `.json` in a folder.
    pub fn read(folder: &Path) -> Result<Self, Failure> {
        let mut trials = Vec::new();
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ending| ending == "json") {
                let trial: Trial = serde_json::from_slice(&fs::read(&path)?)?;
                trials.push(trial);
            }
        }
        trials.sort_by(|a, b| a.app.cmp(&b.app));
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
                let version = Self::plain(&trial.version, 20);
                writeln!(
                    page,
                    "| {} | {version} | {said} |",
                    Self::plain(&trial.app, 80)
                )?;
            }
            writeln!(page)?;
        }
        Ok(page)
    }

    /// The first thing the log says. That is a stranger's text: no part of
    /// it may be a link, a picture or a cell's end.
    fn said(trial: &Trial) -> String {
        let last = trial.openings.last();
        let line = last.and_then(|opening| opening.said.first());
        let kept = line.map_or("", String::as_str).chars().take(160);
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
mod tests {
    use super::*;
    use crate::result::Opening;

    fn trial(app: &str, version: &str, outcomes: &[Outcome]) -> Trial {
        let openings = outcomes.iter().map(|&outcome| Opening {
            outcome,
            seconds: 1,
            said: vec!["it says | `[a](http://b)`".to_owned()],
        });
        Trial {
            app: app.to_owned(),
            package: String::new(),
            version: version.to_owned(),
            install_seconds: 1,
            openings: openings.collect(),
        }
    }

    #[test]
    fn the_stores_file_has_only_what_is_known() {
        let trials = [
            trial("fdroid/a", "1", &[Outcome::Opened]),
            trial("izzy/b", "2", &[Outcome::Ended, Outcome::Ended]),
            trial("play/c", "3", &[Outcome::Untested]),
            trial("fdroid/d", "4", &[Outcome::Empty, Outcome::Opened]),
        ];
        let store = serde_json::to_string(&Store::of(&trials)).unwrap();
        assert_eq!(
            store,
            r#"{"platform":"android","apps":{"fdroid/a":{"version":"1","works":true},"fdroid/d":{"version":"4","works":true},"izzy/b":{"version":"2","works":false,"why":"closes by itself"}}}"#
        );
        let page = Report {
            trials: trials.to_vec(),
        }
        .page()
        .unwrap();
        assert!(page.starts_with("2 of 3 apps open"), "{page}");
        assert!(page.contains("| izzy/b | 2 | `it says  [a](http://b)` |"));
        assert!(page.contains("| fdroid/d | 4 | opened at the second try |"));
    }
}
