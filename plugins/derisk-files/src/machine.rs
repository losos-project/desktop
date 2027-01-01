//! The computer's files, as the check sees them.

use crate::Refusal;
use losos_plugin::Fs;
use losos_plugin::fs::{Metadata, WriteOptions};

/// What the check reads and writes. The tests have a computer of their own.
pub trait Machine {
    /// The whole file.
    ///
    /// # Errors
    /// It is missing or cannot be read.
    fn read(&self, path: &str) -> Result<Vec<u8>, Refusal>;

    /// Whose `path` is and who may change it, without following a link.
    ///
    /// # Errors
    /// It is missing or cannot be looked at.
    fn look_at(&self, path: &str) -> Result<Metadata, Refusal>;

    /// Replaces the file, which everyone may read.
    ///
    /// # Errors
    /// It cannot be written.
    fn write(&self, path: &str, text: &str) -> Result<(), Refusal>;

    /// Removes the file, if it is there.
    ///
    /// # Errors
    /// It is there and cannot be removed.
    fn remove(&self, path: &str) -> Result<(), Refusal>;
}

/// The computer the plugin runs on, through lososd's imports.
#[derive(Debug, Clone, Copy)]
pub struct Host;

impl Machine for Host {
    fn read(&self, path: &str) -> Result<Vec<u8>, Refusal> {
        Fs::read(path).map_err(|error| Refusal::file(path, &error))
    }

    fn look_at(&self, path: &str) -> Result<Metadata, Refusal> {
        Fs::stat(path).map_err(|error| Refusal::file(path, &error))
    }

    fn write(&self, path: &str, text: &str) -> Result<(), Refusal> {
        Fs::write(path, text.as_bytes(), WriteOptions::public())
            .map_err(|error| Refusal::file(path, &error))
    }

    fn remove(&self, path: &str) -> Result<(), Refusal> {
        Fs::remove_if_present(path).map_err(|error| Refusal::file(path, &error))
    }
}
