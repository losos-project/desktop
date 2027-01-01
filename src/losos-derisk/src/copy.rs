//! An installed version of derisk's Flatpak.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, WrapErr, ensure, miette};
use rustix::fs::{FlockOperation, fcntl_lock};

use crate::place::Place;
use crate::version::Version;

/// Its `files` folder, in a folder named after the commit it was built as.
#[derive(Debug)]
pub struct Copy {
    files: PathBuf,
    version: String,
}

impl Copy {
    pub fn new(files: PathBuf) -> Result<Self> {
        let version = files.parent().and_then(Path::file_name);
        let version = version
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric()))
            .ok_or_else(|| miette!("{} is no Flatpak's files", files.display()))?
            .to_owned();
        Ok(Self { files, version })
    }

    pub fn files(&self) -> &Path {
        &self.files
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Whether it can replace the package `image`, in a system whose C library
    /// is `glibc`: PAM's modules, the name service and the graphics drivers
    /// stay the system's, and load into its programs.
    pub fn check(&self, place: &Place, image: &Path, glibc: &Version) -> Result<()> {
        ensure!(!place.has_failed(&self.version), "it failed before");
        let own = fs::read_to_string(self.files.join("system/glibc"))
            .into_diagnostic()
            .wrap_err("it has no programs for outside the sandbox")?;
        ensure!(
            Version::parse(&own).covers(glibc),
            "its C library {} is older than the system's",
            own.trim()
        );
        let is_older = Self::built(&self.files)
            .zip(Self::built(image))
            .is_some_and(|(own, image)| own < image);
        ensure!(!is_older, "the image's copy is newer");
        Ok(())
    }

    /// The time of the commit that `package` was built from, if it says.
    fn built(package: &Path) -> Option<u64> {
        let time = fs::read_to_string(package.join("share/derisk/built")).ok()?;
        time.trim().parse().ok()
    }

    /// Has Flatpak keep the version whose files are in `files` for as long as
    /// the result is open, even after an update: the lock that `flatpak run`
    /// takes.
    pub fn lock(files: &Path) -> Result<File> {
        let path = files.join(".ref");
        let file = File::open(&path)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot open {}", path.display()))?;
        fcntl_lock(&file, FlockOperation::NonBlockingLockShared)
            .into_diagnostic()
            .wrap_err("Flatpak is removing it")?;
        // Flatpak may have moved it away before the lock was there.
        ensure!(path.exists(), "Flatpak has removed it");
        Ok(file)
    }
}

#[cfg(test)]
mod tests;
