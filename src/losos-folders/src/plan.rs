//! The folders one app has here, and the folders above them.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::home::Home;
use crate::wants::Wants;
use losos_asking::{AppId, Installations};

/// The folders the app has to ask for, and whether only to read them.
pub struct Plan(BTreeMap<PathBuf, bool>);

/// What is at a path of an app's tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// On the way to a folder. It shows nothing but that way.
    Way,
    /// One of the person's folders.
    Folder { read_only: bool },
}

impl Plan {
    /// What `app` was published to have and does not have already, because
    /// the person or the computer gave it that. `None` if it is not installed.
    pub fn of(app: &AppId, installed: &Installations, home: &Home) -> Option<Self> {
        let metadata = installed.metadata(app)?;
        let overrides = installed.overrides(app);
        let wanted = Wants::read(std::iter::once(&metadata).chain(&overrides), home);
        let given = Wants::read(&overrides, home);
        let mut folders: BTreeMap<PathBuf, bool> = BTreeMap::new();
        for (folder, read_only) in wanted.folders(home) {
            if !given.hold(&folder) {
                let kept = folders.entry(folder).or_insert(read_only);
                *kept &= read_only;
            }
        }
        // A folder in one that is here already is there with it.
        let inside = |folder: &Path| {
            folder
                .ancestors()
                .skip(1)
                .any(|at| folders.contains_key(at))
        };
        let outer = folders.keys().filter(|folder| !inside(folder)).cloned();
        let outer: Vec<PathBuf> = outer.collect();
        folders.retain(|folder, _| outer.contains(folder));
        Some(Self(folders))
    }

    pub fn entry(&self, at: &Path) -> Option<Entry> {
        if let Some(&read_only) = self.0.get(at) {
            return Some(Entry::Folder { read_only });
        }
        let on_the_way = self.0.keys().any(|folder| folder.starts_with(at));
        (on_the_way || at.as_os_str().is_empty()).then_some(Entry::Way)
    }

    /// The names in `at`, a [`Entry::Way`].
    pub fn names(&self, at: &Path) -> Vec<OsString> {
        let next = |folder: &PathBuf| Some(folder.strip_prefix(at).ok()?.iter().next()?.to_owned());
        let mut names: Vec<OsString> = self.0.keys().filter_map(next).collect();
        names.dedup();
        names
    }
}

#[cfg(test)]
mod tests;
