//! Why a machine's QEMU did not do what it was asked.

use std::io;

/// A `Result` that fails with this crate's [`Error`].
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Why a machine's QEMU did not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The name could lead out of the folder the monitors are in.
    #[error("{0:?} is no machine's name")]
    Name(String),
    /// The machine does not run, or its monitor stopped answering.
    #[error("the machine's monitor does not answer")]
    Monitor(#[from] io::Error),
    /// What the monitor said is not JSON.
    #[error("the machine's monitor said something else than JSON")]
    Json(#[from] serde_json::Error),
    /// QEMU refused.
    #[error("QEMU refused: {description}")]
    Refused {
        /// QEMU's name for the kind of error.
        class: String,
        /// What it says of it.
        description: String,
    },
    /// Every port a card can be plugged into is taken.
    #[error("the machine has no free port for another card")]
    NoPort,
}

impl Error {
    /// Whether QEMU has no device of the name it was given.
    #[must_use]
    pub fn is_missing_device(&self) -> bool {
        matches!(self, Error::Refused { class, .. } if class == "DeviceNotFound")
    }
}
