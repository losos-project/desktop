//! Which of the person's files an app's permissions name.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::home::Home;
use crate::keyfile::KeyFile;

/// The part of `filesystems=` that is in the home, and whether an app may
/// only read it. An empty path is the whole home.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Wants(HashMap<PathBuf, bool>);

impl Wants {
    /// What `layers` come to, each changing the one before it.
    pub fn read<'a>(layers: impl IntoIterator<Item = &'a KeyFile>, home: &Home) -> Self {
        let mut wants = Self::default();
        for layer in layers {
            let entries = layer.list("Context", "filesystems");
            if entries.contains(&"!host:reset") {
                wants.0.clear();
            }
            for entry in entries {
                wants.apply(entry, home);
            }
        }
        wants
    }

    fn apply(&mut self, entry: &str, home: &Home) {
        let (taken, entry) = match entry.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, entry),
        };
        let (name, mode) = match entry.rsplit_once(':') {
            Some((name, mode @ ("ro" | "rw" | "create" | "reset"))) => (name, mode),
            _ => (entry, "rw"),
        };
        let Some(folder) = Self::folder(name, home) else {
            return;
        };
        if taken {
            self.0.remove(&folder);
        } else {
            self.0.insert(folder, mode == "ro");
        }
    }

    /// Flatpak's name for a place, as a folder under the home.
    fn folder(name: &str, home: &Home) -> Option<PathBuf> {
        if matches!(name, "home" | "~" | "host") {
            return Some(PathBuf::new());
        }
        if let Some(under) = name.strip_prefix("~/") {
            return Some(under.into());
        }
        if name.starts_with('/') {
            let under = Path::new(name).strip_prefix(home.path()).ok()?;
            return Some(under.to_owned());
        }
        let (named, rest) = name.split_once('/').unwrap_or((name, ""));
        let at = home.named(named)?;
        Some(if rest.is_empty() {
            at.to_owned()
        } else {
            at.join(rest)
        })
    }

    /// Whether these hold `folder`, by itself or in one that has it.
    pub fn hold(&self, folder: &Path) -> bool {
        folder.ancestors().any(|at| self.0.contains_key(at))
    }

    /// Each folder, and whether it is only to be read. The whole home is
    /// every folder in it that is not hidden.
    pub fn folders(&self, home: &Home) -> Vec<(PathBuf, bool)> {
        let all = self.0.get(Path::new("")).map(|&read_only| {
            let folders = home.folders().into_iter();
            folders.map(move |folder| (folder, read_only))
        });
        let each = self
            .0
            .iter()
            .filter(|(folder, _)| home.real(folder).is_some());
        all.into_iter()
            .flatten()
            .chain(each.map(|(folder, &read_only)| (folder.clone(), read_only)))
            .collect()
    }
}
