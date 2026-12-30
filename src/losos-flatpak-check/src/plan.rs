//! How the catalogue is divided over CI's matrix.

use std::{collections::BTreeMap, fs, path::Path};

use miette::{IntoDiagnostic as _, Result, WrapErr as _, miette};
use serde::{Deserialize, Serialize};

use crate::catalogue::Entry;

/// One job's apps.
#[derive(Debug, Deserialize, Serialize)]
pub struct Part {
    /// What the job is called: the remote, the runtime, and which part of
    /// their apps it has.
    name: String,
    apps: Vec<Entry>,
}

impl Part {
    /// What the job is called.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The apps it reads.
    pub fn apps(&self) -> &[Entry] {
        &self.apps
    }
}

/// Every job's apps.
#[derive(Debug, Deserialize, Serialize)]
pub struct Plan {
    parts: Vec<Part>,
}

impl Plan {
    /// Asks flatpak for the remotes' apps, and divides them.
    pub fn make(remotes: &[&str]) -> Result<Self> {
        let mut parts = Vec::new();
        for remote in remotes {
            parts.extend(Self::divide(remote, Entry::all(remote)?));
        }
        Ok(Self { parts })
    }

    /// Apps on one runtime stay together, as each job installs the runtimes
    /// its apps need. A runtime with few apps shares a job with others.
    fn divide(remote: &str, apps: Vec<Entry>) -> Vec<Part> {
        let mut groups: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        for app in apps {
            groups
                .entry(app.runtime().to_owned())
                .or_default()
                .push(app);
        }
        let (large, small): (Vec<_>, Vec<_>) =
            groups.into_iter().partition(|(_, apps)| apps.len() >= 60);
        let others = small.into_iter().flat_map(|(_, apps)| apps).collect();
        large
            .into_iter()
            .map(|(runtime, apps)| (Self::short(&runtime), apps))
            .chain([("other runtimes".to_owned(), others)])
            .flat_map(|(group, apps)| Self::cut(&format!("{remote}, {group}"), apps))
            .collect()
    }

    /// Cuts a group into parts of at most 90 apps and about 7 GB. Which one
    /// an app is in depends on its ID, so a new app moves no other one.
    fn cut(name: &str, apps: Vec<Entry>) -> Vec<Part> {
        let bytes: u64 = apps.iter().map(Entry::bytes).sum();
        let count = apps
            .len()
            .div_ceil(90)
            .max(usize::try_from(bytes.div_ceil(7_000_000_000)).unwrap_or(usize::MAX));
        let mut parts: Vec<Vec<Entry>> = (0..count).map(|_| Vec::new()).collect();
        for app in apps {
            let sum = app.id().bytes().fold(5381_usize, |sum, byte| {
                sum.wrapping_mul(33).wrapping_add(usize::from(byte))
            });
            parts[sum % count].push(app);
        }
        parts
            .into_iter()
            .enumerate()
            .filter(|(_, apps)| !apps.is_empty())
            .map(|(index, apps)| Part {
                name: format!("{name}, {} of {count}", index + 1),
                apps,
            })
            .collect()
    }

    /// `org.gnome.Platform/x86_64/51` as `gnome 51`.
    fn short(runtime: &str) -> String {
        let mut words = runtime.split('/');
        let id = words.next().unwrap_or_default();
        let branch = words.nth(1).unwrap_or_default();
        let id = id.trim_start_matches("org.").trim_end_matches(".Platform");
        format!("{id} {branch}")
    }

    /// Writes the plan, and prints the matrix GitHub Actions takes.
    pub fn write(&self, path: &Path) -> Result<()> {
        #[derive(Serialize)]
        struct Job<'a> {
            part: usize,
            name: &'a str,
        }
        #[derive(Serialize)]
        struct Matrix<'a> {
            include: Vec<Job<'a>>,
        }
        fs::write(path, serde_json::to_vec(self).into_diagnostic()?)
            .into_diagnostic()
            .wrap_err_with(|| format!("writing {}", path.display()))?;
        let include = self
            .parts
            .iter()
            .enumerate()
            .map(|(part, Part { name, .. })| Job { part, name })
            .collect();
        let matrix = serde_json::to_string(&Matrix { include }).into_diagnostic()?;
        println!("{matrix}");
        Ok(())
    }

    /// Reads a written plan.
    pub fn read(path: &Path) -> Result<Self> {
        let text = fs::read(path)
            .into_diagnostic()
            .wrap_err_with(|| format!("reading {}", path.display()))?;
        serde_json::from_slice(&text).into_diagnostic()
    }

    /// The apps of all its parts.
    pub fn apps(&self) -> impl Iterator<Item = &Entry> {
        self.parts.iter().flat_map(|part| &part.apps)
    }

    /// One of its parts, by its number.
    pub fn part(&self, number: &str) -> Result<&Part> {
        let number: usize = number.parse().into_diagnostic()?;
        self.parts
            .get(number)
            .ok_or_else(|| miette!("the plan has {} parts, not {number}", self.parts.len()))
    }
}
