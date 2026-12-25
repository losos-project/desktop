//! Where installed extensions live and how one gets there. Each is unpacked
//! under `~/.local/share/danube/extensions/<id>/`, the id being the one
//! Chrome would give it ([`Manifest::id`]), so the same extension installed
//! twice replaces itself, when its signature shows that it is the same
//! ([`Replace`]). `~/.config/danube/extensions` lists one
//! `<id> enabled|disabled` per line; an extension absent from it is enabled,
//! so a fresh install needs no line.
//!
//! An install takes a `.zip`, a Chrome `.crx` (a zip after its header), a
//! Firefox `.xpi` (a zip under another name) or an unpacked directory. The
//! zip crate reads the archive, built with deflate and nothing else: the
//! extension stores write entries stored or deflated, and a reader of our
//! own was more code to keep right than the crate is to depend on.

mod install;
mod paths;
mod unpack;

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::crx;
use super::manifest::{self, Manifest};

pub use paths::{contained, safe_relative};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{path}: {source}")]
    Manifest {
        path: PathBuf,
        source: manifest::Error,
    },
    #[error("{0} is not a zip, crx, xpi or directory")]
    Format(PathBuf),
    #[error("the archive is malformed: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("the archive holds a path it may not: {0}")]
    Path(String),
    #[error("{0}: no such extension")]
    Unknown(String),
    #[error("{path} was refused: {source}")]
    Crx { path: PathBuf, source: crx::Error },
    #[error(
        "{name} ({id}) is installed already, and nothing shows this package is by the same author; \
         install it with --replace if you made it or trust it"
    )]
    Unproven { name: String, id: String },
}

/// What an install may take the place of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replace {
    /// An earlier version signed with the same key, and nothing else.
    Proven,
    /// Whatever has the package's id: the person said so.
    Anything,
}

/// One installed extension: where it is and whether the person turned it
/// off.
#[derive(Debug)]
pub struct Installed {
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub enabled: bool,
}

/// The two paths above, kept together so the runtime and the `install-extension`
/// command agree on them.
#[derive(Clone, Debug)]
pub struct Store {
    pub root: PathBuf,
    pub state: PathBuf,
}

impl Store {
    #[must_use]
    pub fn new(home: &Path) -> Self {
        Self {
            root: home.join(".local/share/danube/extensions"),
            state: home.join(".config/danube/extensions"),
        }
    }

    /// Every installed extension whose manifest still parses, in id order.
    /// `lang` picks the `_locales` messages its strings are shown in.
    pub fn list(&self, lang: &str) -> Vec<Installed> {
        let state = self.read_state();
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            match Manifest::load(&dir, lang) {
                Ok(manifest) => found.push(Installed {
                    enabled: state.get(&id).copied().unwrap_or(true),
                    id,
                    dir,
                    manifest,
                }),
                // A half-written or foreign directory stays out of the way
                // rather than breaking every other extension.
                Err(error) => tracing::warn!("{}: {error}", dir.display()),
            }
        }
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    /// Removes an extension's files and its state line.
    ///
    /// # Errors
    /// When it is not installed, or its files or the list of what is off
    /// cannot be written.
    pub fn uninstall(&self, id: &str) -> Result<(), Error> {
        let dir = self.root.join(id);
        if !dir.is_dir() {
            return Err(Error::Unknown(id.to_string()));
        }
        fs::remove_dir_all(&dir)?;
        let mut state = self.read_state();
        state.remove(id);
        self.write_state(&state)
    }

    /// Turns an extension on or off.
    ///
    /// # Errors
    /// When the list of what is off cannot be written.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), Error> {
        let mut state = self.read_state();
        if enabled {
            // Enabled is the default, so the line goes rather than stays.
            state.remove(id);
        } else {
            state.insert(id.to_string(), false);
        }
        self.write_state(&state)
    }

    fn read_state(&self) -> BTreeMap<String, bool> {
        let mut state = BTreeMap::new();
        if let Ok(text) = fs::read_to_string(&self.state) {
            for line in text.lines() {
                let mut words = line.split_whitespace();
                if let (Some(id), Some(word)) = (words.next(), words.next()) {
                    state.insert(id.to_string(), word != "disabled");
                }
            }
        }
        state
    }

    fn write_state(&self, state: &BTreeMap<String, bool>) -> Result<(), Error> {
        if let Some(parent) = self.state.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut text = String::new();
        for (id, enabled) in state {
            text.push_str(id);
            text.push(' ');
            text.push_str(if *enabled { "enabled" } else { "disabled" });
            text.push('\n');
        }
        // Written whole then renamed, so a crash leaves the old list, never
        // half of the new one.
        let temp = self.state.with_extension("tmp");
        fs::File::create(&temp)?.write_all(text.as_bytes())?;
        fs::rename(&temp, &self.state)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
