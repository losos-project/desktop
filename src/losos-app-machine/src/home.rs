//! An app's home folder, from the time it ran in a machine.

use std::fs;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

use crate::names::AppId;
use crate::person::Person;

/// In a machine, an app's home is a folder apart. Under Flatpak alone it is
/// `home` in the folder of the app's data (nixos/modules/flatpak-sandbox.nix).
#[derive(Debug)]
pub struct Home {
    old: PathBuf,
    new: PathBuf,
    /// Says that it was brought: what the person deletes stays deleted.
    brought: PathBuf,
}

impl Home {
    pub fn of(person: &Person, app: &AppId) -> Self {
        let old = person.home_for(app);
        Self {
            new: person.data(app).join("home"),
            brought: old.with_file_name(format!("{app}.brought")),
            old,
        }
    }

    /// Copies what the app kept there and has not here, once. The old folder
    /// stays, for a machine to use.
    pub fn bring(&self) -> Result<()> {
        if self.brought.exists() || !self.old.is_dir() {
            return Ok(());
        }
        Self::copy(&self.old, &self.new)
            .and_then(|()| fs::write(&self.brought, ""))
            .into_diagnostic()
            .wrap_err_with(|| format!("copying {}", self.old.display()))
    }

    /// The app may have left links in either folder. None is followed.
    fn copy(from: &Path, to: &Path) -> Result<(), Error> {
        let kind = fs::symlink_metadata(from)?.file_type();
        let there = match fs::symlink_metadata(to) {
            Ok(there) => Some(there.is_dir()),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        if kind.is_dir() && there != Some(false) {
            fs::create_dir_all(to)?;
            for entry in fs::read_dir(from)? {
                let entry = entry?;
                // The machine mounts the app's data here.
                if entry.file_name() != ".var" {
                    Self::copy(&entry.path(), &to.join(entry.file_name()))?;
                }
            }
        } else if there.is_some() {
            return Ok(());
        } else if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(from)?, to)?;
        } else if kind.is_file() {
            fs::copy(from, to)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
