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
    /// ones. The system calls are never one: no app has an exception there.
    pub fn pick(results: &Path, tried: &[&str]) -> Result<Option<Self>, Failure> {
        let trials: Vec<Trial> = serde_json::from_slice(&fs::read(results)?)?;
        Ok(Self::of(trials, tried))
    }

    fn of(trials: Vec<Trial>, tried: &[&str]) -> Option<Self> {
        let mut causes: BTreeMap<Part, Vec<Trial>> = BTreeMap::new();
        for trial in trials {
            if let Verdict::Ours(parts) = &trial.verdict
                && let [part] = parts[..]
                && part != Part::SystemCalls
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
            let id = &trial.app.id;
            let came = trial.first().words();
            writeln!(apps, "- `{id}` {came}")?;
            writeln!(text, "== {id} ({}) {came}. It printed:", trial.app.runtime)?;
            for line in trial.seen(Way::Ours).take(1).flat_map(|o| &o.seen.said) {
                writeln!(text, "{line}")?;
            }
        }
        fs::write(out.join("apps.md"), apps)?;
        fs::write(out.join("text.txt"), text)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trials() -> Vec<Trial> {
        let trial = |id: &str, parts: &str| {
            let json = format!(
                r#"{{"app": {{"id": "{id}", "version": "1", "commit": "", "runtime": "", "megabytes": 0}},
                    "verdict": {{"is": "ours", "of": [{parts}]}}, "wavers": false,
                    "install_seconds": 1, "openings": []}}"#
            );
            serde_json::from_str(&json).unwrap()
        };
        vec![
            trial("a", r#""launcher""#),
            trial("b", r#""allocator""#),
            trial("c", r#""launcher""#),
            trial("d", r#""system-calls""#),
            trial("e", r#""system-calls""#),
            trial("f", r#""system-calls""#),
            trial("g", r#""allocator", "overrides""#),
        ]
    }

    #[test]
    fn the_part_that_breaks_the_most_apps_is_next() {
        let next = |tried: &[&str]| {
            let cause = Cause::of(trials(), tried)?;
            Some((cause.part.slug(), cause.trials.len()))
        };
        assert_eq!(next(&[]), Some(("launcher".to_owned(), 2)));
        assert_eq!(next(&["launcher"]), Some(("allocator".to_owned(), 1)));
        assert_eq!(next(&["launcher", "allocator"]), None);
    }
}
