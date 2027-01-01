//! Where things are, and which Flatpak this start of the computer uses.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::warn;

/// The folders of this program. The tests have a root of their own.
#[derive(Debug)]
pub struct Place {
    root: PathBuf,
}

impl Default for Place {
    fn default() -> Self {
        Self::at("/")
    }
}

impl Place {
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Where the Flatpak's files are while it is in use. Its programs look
    /// for their own libraries there.
    pub fn app(&self) -> PathBuf {
        self.root.join("app")
    }

    /// Whether a Flatpak's files are there.
    pub fn is_mounted(&self) -> bool {
        self.app().join(".ref").exists()
    }

    /// The `files` folder of the Flatpak that was checked at this start, if
    /// there is one: a line that the check wrote.
    pub fn checked(&self) -> Option<PathBuf> {
        let line = fs::read_to_string(self.run().join("files")).ok()?;
        let path = PathBuf::from(line.trim_end_matches('\n'));
        path.is_absolute().then_some(path)
    }

    /// The version in use, which everything of derisk starts from. None means
    /// the image's copy.
    pub fn used(&self) -> Option<String> {
        let version = fs::read_to_string(self.run().join("version")).ok()?;
        let version = version.trim();
        (!version.is_empty() && self.is_mounted()).then(|| version.to_owned())
    }

    /// Has derisk start from the Flatpak of this version from now on.
    pub fn use_version(&self, version: &str) -> Result<()> {
        let (new, to) = (self.run().join("version.new"), self.run().join("version"));
        fs::write(&new, format!("{version}\n"))
            .and_then(|()| fs::rename(&new, &to))
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot write {}", to.display()))
    }

    /// Whether this version did not work on this computer before.
    pub fn has_failed(&self, version: &str) -> bool {
        fs::read_to_string(self.failures()).is_ok_and(|all| all.lines().any(|l| l == version))
    }

    /// Has derisk start from the image's copy from now on, and never again
    /// from the version in use. `result` is how systemd says that a service
    /// ended; a service that ended well is no failure.
    pub fn fail(&self, result: Option<&str>) -> Result<()> {
        let Some(version) = self.used().filter(|_| result != Some("success")) else {
            return Ok(());
        };
        warn!(
            version,
            result, "derisk's Flatpak failed: the image's copy takes over"
        );
        // First what ends it now; the record is for the next starts.
        fs::remove_file(self.run().join("version"))
            .into_diagnostic()
            .wrap_err("cannot go back to the image's copy")?;
        let failures = self.failures();
        fs::create_dir_all(failures.parent().unwrap_or(&self.root))
            .and_then(|()| {
                fs::File::options()
                    .append(true)
                    .create(true)
                    .open(&failures)
            })
            .and_then(|mut file| {
                writeln!(file, "{version}")?;
                file.sync_all()
            })
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot write {}", failures.display()))
    }

    /// The program `name` of the Flatpak.
    pub fn program(&self, name: &Path) -> PathBuf {
        self.app().join("system/bin").join(name)
    }

    pub fn run(&self) -> PathBuf {
        self.root.join("run/losos-derisk")
    }

    fn failures(&self) -> PathBuf {
        self.root.join("var/lib/losos-derisk/failed")
    }
}

#[cfg(test)]
mod tests;
