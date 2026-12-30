//! An app's home folder, from the time it ran in a machine.

use std::fs;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

use crate::names::AppId;
use crate::person::Person;

/// In a machine, an app's home is a folder apart. Under Flatpak alone it is
/// the folder of the app's data (nixos/modules/flatpak-sandbox.nix).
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
            new: person.data(app),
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
mod tests {
    use super::*;

    #[test]
    fn what_the_app_kept_comes_along_once_and_changes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let person = Person {
            uid: 1000,
            gid: 1000,
            home: folder.path().join("home"),
            runtime: folder.path().join("run"),
        };
        let app = AppId::parse("org.gimp.GIMP").unwrap();
        let (old, new) = (person.home_for(&app), person.data(&app));
        fs::create_dir_all(old.join(".var/app")).unwrap();
        fs::create_dir_all(old.join(".gimp")).unwrap();
        fs::create_dir_all(new.join(".gimp")).unwrap();
        fs::write(old.join(".gimp/brushes"), "old").unwrap();
        fs::write(old.join(".gimp/colours"), "old").unwrap();
        fs::write(new.join(".gimp/colours"), "new").unwrap();
        let outside = folder.path().join("outside");
        fs::create_dir(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, new.join("Pictures")).unwrap();
        fs::create_dir(old.join("Pictures")).unwrap();
        fs::write(old.join("Pictures/a"), "").unwrap();

        Home::of(&person, &app).bring().unwrap();
        let read = |name: &str| fs::read_to_string(new.join(name)).unwrap();
        assert_eq!(read(".gimp/brushes"), "old");
        assert_eq!(read(".gimp/colours"), "new");
        assert!(!new.join(".var").exists());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        fs::remove_file(new.join(".gimp/brushes")).unwrap();
        Home::of(&person, &app).bring().unwrap();
        assert!(!new.join(".gimp/brushes").exists());
        assert!(old.join(".gimp/brushes").exists());
    }
}
