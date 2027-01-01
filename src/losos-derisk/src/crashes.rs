//! The versions of derisk's Flatpak whose programs crashed for a person.

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use tracing::warn;

/// The files that a person's crashes are noted in: in their home, and for the
/// login screen's user, who has none, in its folder for this login.
#[derive(Debug)]
pub struct Crashes(Vec<PathBuf>);

impl Crashes {
    pub fn of_person() -> Self {
        let home = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"));
        let login = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        Self::in_folders(home.into_iter().chain(login))
    }

    pub fn in_folders(folders: impl IntoIterator<Item = PathBuf>) -> Self {
        let file = |folder: PathBuf| folder.join("losos-derisk/crashed");
        Self(folders.into_iter().map(file).collect())
    }

    pub fn has(&self, version: &str) -> bool {
        self.0.iter().any(|file| {
            fs::read_to_string(file).is_ok_and(|all| all.lines().any(|line| line == version))
        })
    }

    /// Notes it in the first place that can be written. Where none can, the
    /// version is tried again the next time.
    pub fn add(&self, version: &str) {
        let noted = self.0.iter().any(|file| Self::note(file, version).is_ok());
        if !noted {
            warn!(version, "the crash could not be noted");
        }
    }

    fn note(file: &PathBuf, version: &str) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = fs::File::options().append(true).create(true).open(file)?;
        writeln!(file, "{version}")
    }
}

#[cfg(test)]
mod tests;
