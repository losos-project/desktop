//! The person's hidden files that the terminal starts out with.

use std::fs;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use crate::home::Home;

/// Copies, made once. What the person or a program in the container changes
/// after that is not brought over, in either direction.
#[derive(Debug)]
pub struct Settings<'a> {
    home: &'a Home,
    /// By their paths in the home folder.
    names: &'a [PathBuf],
}

impl<'a> Settings<'a> {
    pub const fn new(home: &'a Home, names: &'a [PathBuf]) -> Self {
        Self { home, names }
    }

    pub fn bring(&self) {
        let own = self.home.own();
        let brought = own.with_file_name("brought");
        if self.home.base() != own || brought.exists() {
            return;
        }
        for name in self.names {
            let (from, to) = (self.home.theirs().join(name), own.join(name));
            if let Err(error) =
                Self::parents(self.home.theirs(), &own, name).and_then(|()| Self::copy(&from, &to))
            {
                tracing::warn!(%error, from = %from.display(), "the terminal has no copy");
            }
        }
        if let Err(error) = fs::write(&brought, "") {
            tracing::warn!(%error, "the settings will be copied again");
        }
    }

    /// The folders above `name`, as open or closed to others as theirs are.
    fn parents(theirs: &Path, own: &Path, name: &Path) -> Result<(), Error> {
        let Some(above) = name.parent().filter(|above| !above.as_os_str().is_empty()) else {
            return Ok(());
        };
        Self::parents(theirs, own, above)?;
        if theirs.join(above).is_dir() && !own.join(above).exists() {
            fs::create_dir(own.join(above))?;
            let like = fs::metadata(theirs.join(above))?.permissions();
            fs::set_permissions(own.join(above), like)?;
        }
        Ok(())
    }

    /// Copies files, folders and links, and nothing over what is there.
    fn copy(from: &Path, to: &Path) -> Result<(), Error> {
        let kind = match fs::symlink_metadata(from) {
            Ok(kind) => kind,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        if fs::symlink_metadata(to).is_ok() {
            return Ok(());
        }
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(from)?, to)
        } else if kind.is_dir() {
            fs::create_dir(to)?;
            for entry in fs::read_dir(from)? {
                let entry = entry?;
                Self::copy(&entry.path(), &to.join(entry.file_name()))?;
            }
            fs::set_permissions(to, kind.permissions())
        } else if kind.is_file() {
            fs::copy(from, to).map(drop)
        } else {
            // A socket or a pipe is of a program that runs outside.
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
