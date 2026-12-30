//! Why something could not be done with a machine.

use std::io;

use zbus::DBusError;

/// A `Result` that fails with this crate's [`Error`].
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Why something could not be done with a machine.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The definition cannot be read.
    #[error("the machine's definition is not readable: {0}")]
    Definition(String),
    /// The definition asks for something that is not built.
    #[error("the machine has {0}, which LosOS cannot give a machine")]
    Unsupported(String),
    /// No machine has that name.
    #[error("there is no machine called {0}")]
    NoMachine(String),
    /// The name, or a disk's, cannot be one.
    #[error("{0:?} cannot be a name here")]
    Name(String),
    /// What was asked does not go with how things are.
    #[error("{0}")]
    Conflict(String),
    /// Whoever asks may not.
    #[error("{0}")]
    Refused(String),
    /// The machine does not run, or not far enough.
    #[error("the machine does not answer: {0}")]
    Silent(String),
    /// Its QEMU did not do it.
    #[error(transparent)]
    Monitor(#[from] losos_vm::Error),
    /// A program failed.
    #[error("{0}")]
    Program(String),
    /// A file could not be read or written.
    #[error("{0}: {1}")]
    File(String, #[source] io::Error),
}

impl Error {
    /// What makes an I/O error of `what` one of these.
    pub fn file(what: impl core::fmt::Display) -> impl FnOnce(io::Error) -> Error {
        let what = what.to_string();
        move |error| Error::File(what, error)
    }
}

impl From<roxmltree::Error> for Error {
    fn from(error: roxmltree::Error) -> Error {
        Error::Definition(error.to_string())
    }
}

/// The same, as callers over D-Bus are told it.
#[derive(Debug, DBusError)]
#[zbus(prefix = "org.losos.Machines.Error")]
pub enum Failure {
    /// The bus itself failed.
    #[zbus(error)]
    Bus(zbus::Error),
    /// Whoever asks may not.
    Refused(String),
    /// No machine has that name.
    NoMachine(String),
    /// The machine does not run, or not far enough.
    Silent(String),
    /// Anything else.
    Failed(String),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Failure {
        let text = error.to_string();
        match error {
            Error::Refused(_) => Failure::Refused(text),
            Error::NoMachine(_) => Failure::NoMachine(text),
            Error::Silent(_) => Failure::Silent(text),
            _ => Failure::Failed(text),
        }
    }
}
