//! What a drive's unit, which is root's, leaves in `/run` for the unit that
//! clears up after it and for the person who asked for the drive.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use miette::{bail, IntoDiagnostic, Result, WrapErr};
use serde::{Deserialize, Serialize};

use crate::{Listed, Plug};

/// How far a drive is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Handed to the machine, as this.
    Opening(Plug),
    /// The machine has it, as this, and it is encrypted: it waits there for
    /// its password.
    Locked(Plug),
    /// The machine has it, as this, and mounted it under this name.
    Open(Plug, String),
}

impl State {
    /// What the machine was handed.
    #[must_use]
    pub fn plug(&self) -> &Plug {
        match self {
            Self::Opening(plug) | Self::Locked(plug) | Self::Open(plug, _) => plug,
        }
    }
}

/// Where one drive's state is kept.
#[derive(Debug, Clone)]
pub struct Record(PathBuf);

impl Record {
    /// The record of the drive on `device`.
    ///
    /// # Errors
    /// `device` is no name of a device, but could lead elsewhere.
    pub fn of(device: &str) -> Result<Self> {
        Self::under(Path::new("/run/losos-files-drives"), device)
    }

    /// The same, kept in the folder `dir`.
    ///
    /// # Errors
    /// As [`Record::of`].
    pub fn under(dir: &Path, device: &str) -> Result<Self> {
        if device.is_empty() || !device.bytes().all(|b| b.is_ascii_alphanumeric()) {
            bail!("{device:?} is not a device's name");
        }
        Ok(Self(dir.join(device)))
    }

    /// What it says, if there is one.
    #[must_use]
    pub fn read(&self) -> Option<State> {
        serde_json::from_slice(&fs::read(&self.0).ok()?).ok()
    }

    /// Whether the machine has the drive, or is being given it, and nobody
    /// is asked for its password. `listed` is what the machine has, which
    /// shows an unlocked drive before the program that holds it has looked.
    #[must_use]
    pub fn is_open(&self, listed: &[Listed]) -> bool {
        match self.read() {
            Some(State::Opening(_) | State::Open(..)) => true,
            Some(State::Locked(plug)) => listed
                .iter()
                .any(|one| one.serial() == plug.serial() && one.name().is_some()),
            None => false,
        }
    }

    /// Says `state`, at once and whole.
    ///
    /// # Errors
    /// It cannot be written.
    pub fn write(&self, state: &State) -> Result<()> {
        let text = serde_json::to_vec(state).into_diagnostic()?;
        let partial = self.0.with_extension("new");
        fs::write(&partial, text)
            .and_then(|()| fs::rename(&partial, &self.0))
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot write {}", self.0.display()))
    }

    /// Says why the drive could not be opened. That is a file beside the
    /// record: what the machine has of the drive must still be taken back.
    ///
    /// # Errors
    /// It cannot be written.
    pub fn fail(&self, why: &str) -> Result<()> {
        fs::write(self.failed(), why)
            .into_diagnostic()
            .wrap_err("cannot write why a drive was not opened")
    }

    /// Why it could not be opened, if that was tried after `asked`.
    #[must_use]
    pub fn failure(&self, asked: SystemTime) -> Option<String> {
        let file = self.failed();
        let failed = fs::metadata(&file).ok()?.modified().ok()?;
        (failed >= asked).then(|| fs::read_to_string(file).ok())?
    }

    /// Forgets why it could not be opened.
    ///
    /// # Errors
    /// It is there and cannot be removed.
    pub fn retry(&self) -> Result<()> {
        Self::delete(&self.failed())
    }

    fn failed(&self) -> PathBuf {
        self.0.with_extension("failed")
    }

    /// Forgets the drive.
    ///
    /// # Errors
    /// The record is there and cannot be removed.
    pub fn remove(&self) -> Result<()> {
        Self::delete(&self.0)
    }

    fn delete(file: &Path) -> Result<()> {
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error)
                .into_diagnostic()
                .wrap_err("cannot forget a drive"),
            _ => Ok(()),
        }
    }
}
