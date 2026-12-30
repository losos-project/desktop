use std::ffi::OsString;
use std::io::ErrorKind;
use std::process::Command;

use tracing::warn;

/// The command that says whether Windows' apps may draw with the card, as
/// the person chose in Settings.
#[derive(Debug)]
pub struct Permission(Vec<OsString>);

impl Permission {
    /// `command` is a program and what it is given. Without one they may.
    pub const fn new(command: Vec<OsString>) -> Self {
        Self(command)
    }

    /// Asked for every program that starts, so a change needs no restart.
    pub fn given(&self) -> bool {
        let Some((program, given)) = self.0.split_first() else {
            return true;
        };
        match Command::new(program).args(given).status() {
            Ok(status) => status.success(),
            // Without the setting there is nothing that forbids it.
            Err(error) if error.kind() == ErrorKind::NotFound => true,
            Err(error) => {
                warn!(%error, "nothing says whether Windows may use the card");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests;
