//! The terminal's home folder.

use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

use crate::config::Shared;

/// In the container it is where the person's is. Its hidden files are its
/// own, and the person's folders are mounted into it.
#[derive(Clone, Debug)]
pub struct Home {
    /// The person's.
    theirs: PathBuf,
    shared: Shared,
}

impl Home {
    pub fn new(theirs: &Path, shared: Shared) -> Self {
        Self {
            theirs: theirs.to_owned(),
            shared,
        }
    }

    /// The person's.
    pub fn theirs(&self) -> &Path {
        &self.theirs
    }

    pub const fn shared(&self) -> Shared {
        self.shared
    }

    /// The terminal's own, on the computer.
    pub fn own(&self) -> PathBuf {
        self.theirs.join(".local/share/losos-terminal/home")
    }

    /// What is mounted at the home's place.
    pub fn base(&self) -> PathBuf {
        match self.shared {
            Shared::All => self.theirs.clone(),
            Shared::Folders | Shared::None => self.own(),
        }
    }

    /// Makes the terminal's own, and in it a place for each folder to come.
    pub fn prepare(&self) -> Result<()> {
        let own = self.own();
        std::fs::create_dir_all(&own)
            .into_diagnostic()
            .wrap_err_with(|| format!("making {}", own.display()))?;
        let folders = self.folders();
        for name in Self::visible(&own) {
            // The place of a folder that is gone. One with files in it is the
            // terminal's, and stays.
            if !folders.contains(&name) && self.link(&name).is_none() {
                let _ = std::fs::remove_dir(own.join(&name));
            }
        }
        for name in folders {
            std::fs::create_dir_all(own.join(&name))
                .into_diagnostic()
                .wrap_err_with(|| format!("a place for {}", Path::new(&name).display()))?;
        }
        Ok(())
    }

    /// The person's folders the terminal has, by name.
    pub fn folders(&self) -> Vec<OsString> {
        if self.shared != Shared::Folders {
            return Vec::new();
        }
        let mut names = Self::visible(&self.theirs);
        names.retain(|name| self.theirs.join(name).is_dir() && self.link(name).is_none());
        names
    }

    /// Where the person's `name` leads, if it is a link to what a program in
    /// the container made ([`crate::links::Links`]).
    pub fn link(&self, name: &OsString) -> Option<PathBuf> {
        let target = std::fs::read_link(self.theirs.join(name)).ok()?;
        target.starts_with(self.own()).then_some(target)
    }

    pub fn visible(folder: &Path) -> Vec<OsString> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let names = entries.map(|entry| entry.file_name());
        names
            .filter(|name| !Self::hidden(name.as_bytes()))
            .collect()
    }

    const fn hidden(name: &[u8]) -> bool {
        matches!(name.first(), Some(b'.'))
    }

    /// The computer's path for a folder of the container's. A folder that is
    /// the container's alone, such as `/tmp`, has none.
    pub fn outside(&self, folder: &Path) -> Option<PathBuf> {
        let within = folder.strip_prefix(&self.theirs).ok()?;
        if within.components().any(|part| part == Component::ParentDir) {
            return None;
        }
        let first = within.components().next();
        let theirs = first.is_none_or(|first| {
            let name = first.as_os_str();
            !Self::hidden(name.as_bytes()) && self.theirs.join(name).exists()
        });
        let whole = self.shared == Shared::All || (self.shared == Shared::Folders && theirs);
        let base = if whole {
            self.theirs.clone()
        } else {
            self.own()
        };
        Some(base.join(within))
    }
}

#[cfg(test)]
mod tests;
