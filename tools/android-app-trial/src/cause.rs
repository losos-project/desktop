//! The next problem for a coding agent, out of a whole report: one way in
//! which apps fail, and the apps that do (.github/workflows/app-fixes.yml).

use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path};

use crate::{
    Failure,
    result::{Outcome, Trial},
    windows::Windows,
};

/// More apps than an agent has use for.
enum Most {
    Apps = 20,
}

/// What the log says of a failure, as far as it tells them apart.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Fault {
    /// Its own code or a library of the Pixel's crashed.
    Crash,
    /// It ended with a Java exception.
    Exception,
    Ended,
    Empty,
    NoWindow,
    NotInstalled,
}

pub struct Cause {
    fault: Fault,
    trials: Vec<Trial>,
}

impl Fault {
    const fn slug(self) -> &'static str {
        match self {
            Self::Crash => "crash",
            Self::Exception => "exception",
            Self::Ended => "ended",
            Self::Empty => "empty-window",
            Self::NoWindow => "no-window",
            Self::NotInstalled => "not-installed",
        }
    }

    /// None for an app that opens, and for one that LosOS can do nothing
    /// for.
    fn of(trial: &Trial) -> Option<Self> {
        let logged = |words: &str| trial.logged().iter().any(|line| line.contains(words));
        // The stores of Google and Huawei hand out apps that check where
        // they run, as banks' do, and Android refuses the very old ones.
        let theirs = ["play/", "appgallery/"]
            .iter()
            .any(|store| trial.app().starts_with(store));
        if theirs || logged(Windows::hidden()) || logged("INSTALL_FAILED_DEPRECATED_SDK_VERSION") {
            return None;
        }
        let shown = match trial.outcome() {
            Outcome::Opened | Outcome::Untested => return None,
            Outcome::Refused => return Some(Self::NotInstalled),
            Outcome::Empty => Self::Empty,
            Outcome::NoWindow => Self::NoWindow,
            Outcome::Ended => Self::Ended,
        };
        // An app can end and leave its empty window.
        Some(if logged("F/DEBUG") {
            Self::Crash
        } else if logged("FATAL EXCEPTION") {
            Self::Exception
        } else {
            shown
        })
    }
}

impl Cause {
    /// The way in which the most apps fail, without the `tried` ones.
    pub fn pick(results: &Path, tried: &[&str]) -> Result<Option<Self>, Failure> {
        let trials: Vec<Trial> = serde_json::from_slice(&fs::read(results)?)?;
        Ok(Self::of(trials, tried))
    }

    fn of(trials: Vec<Trial>, tried: &[&str]) -> Option<Self> {
        let mut causes: BTreeMap<Fault, Vec<Trial>> = BTreeMap::new();
        for trial in trials {
            if let Some(fault) = Fault::of(&trial)
                && !tried.contains(&fault.slug())
            {
                causes.entry(fault).or_default().push(trial);
            }
        }
        let (fault, trials) = causes.into_iter().max_by_key(|(_, trials)| trials.len())?;
        Some(Self { fault, trials })
    }

    /// `cause` has its name, `apps.md` the apps for the pull request, and
    /// `text.txt` what the phone logged of them, which strangers wrote.
    pub fn write(&self, out: &Path) -> Result<(), Failure> {
        fs::create_dir_all(out)?;
        fs::write(out.join("cause"), self.fault.slug())?;
        let mut apps = String::new();
        let mut text = String::new();
        for trial in self.trials.iter().take(Most::Apps as usize) {
            let (app, came) = (trial.app(), trial.outcome().words());
            writeln!(apps, "- `{app}` {came}")?;
            writeln!(text, "== {app} {came}. The phone logged:")?;
            for line in trial.logged() {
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
