//! What a drive's unit, which is root's, leaves in `/run` for the unit that
//! clears up after it and for the person who asked for the drive.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use miette::{bail, IntoDiagnostic, Result, WrapErr};
use serde::{Deserialize, Serialize};

use crate::Plug;

/// How far a drive is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Handed to the machine, as this.
    Opening(Plug),
    /// The machine has it, as this, and mounted it under this name.
    Open(Plug, String),
    /// It could not be opened, and why.
    Failed(String),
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

    /// Whether the machine has the drive, or is being given it.
    #[must_use]
    pub fn is_open(&self) -> bool {
        matches!(self.read(), Some(State::Opening(_) | State::Open(..)))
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

    /// Forgets the drive.
    ///
    /// # Errors
    /// The record is there and cannot be removed.
    pub fn remove(&self) -> Result<()> {
        match fs::remove_file(&self.0) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error)
                .into_diagnostic()
                .wrap_err("cannot forget a drive"),
            _ => Ok(()),
        }
    }
}
