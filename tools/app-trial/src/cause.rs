//! The next problem for a coding agent, out of a whole report: one part of
//! LosOS's, and the apps that it breaks (.github/workflows/app-fixes.yml).

use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path};

use crate::{
    Failure,
    result::{Trial, Verdict},
    way::{Part, Way},
};

/// More apps than an agent has use for.
enum Most {
    Apps = 20,
}

pub struct Cause {
    part: Part,
    trials: Vec<Trial>,
}

impl Cause {
    /// The part that breaks the most apps on its own, without the `tried`
    /// ones. The system calls are never one, as no app has an exception
    /// there, and nor is machine code, which the person allows an app.
    pub fn pick(results: &Path, tried: &[&str]) -> Result<Option<Self>, Failure> {
        let trials: Vec<Trial> = serde_json::from_slice(&fs::read(results)?)?;
        Ok(Self::of(trials, tried))
    }

    fn of(trials: Vec<Trial>, tried: &[&str]) -> Option<Self> {
        let mut causes: BTreeMap<Part, Vec<Trial>> = BTreeMap::new();
        for trial in trials {
            if let Verdict::Ours(parts) = trial.verdict()
                && let [part] = parts[..]
                && !matches!(part, Part::SystemCalls | Part::Jit)
                && !tried.contains(&part.slug().as_str())
            {
                causes.entry(part).or_default().push(trial);
            }
        }
        let (part, trials) = causes.into_iter().max_by_key(|(_, trials)| trials.len())?;
        Some(Self { part, trials })
    }

    /// `cause` has its name, `apps.md` the apps for the pull request, and
    /// `text.txt` what they printed, which strangers wrote.
    pub fn write(&self, out: &Path) -> Result<(), Failure> {
        fs::create_dir_all(out)?;
        fs::write(out.join("cause"), self.part.slug())?;
        let mut apps = String::new();
        let mut text = String::new();
        for trial in self.trials.iter().take(Most::Apps as usize) {
            let id = trial.app().id();
            let came = trial.first().words();
            writeln!(apps, "- `{id}` {came}")?;
            writeln!(
                text,
                "== {id} ({}) {came}. It printed:",
                trial.app().runtime()
            )?;
            for line in trial
                .seen(Way::Ours)
                .take(1)
                .flat_map(|opening| opening.seen().said())
            {
                writeln!(text, "{line}")?;
            }
        }
        fs::write(out.join("apps.md"), apps)?;
        fs::write(out.join("text.txt"), text)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
