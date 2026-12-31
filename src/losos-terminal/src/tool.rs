//! The programs this one starts.

use std::path::PathBuf;
use std::process::Command;

use miette::Result;

use crate::config::Config;

#[derive(Clone, Copy, Debug)]
pub enum Tool {
    Getent,
    Nsenter,
    Pasta,
    Script,
    Setpriv,
    Systemctl,
    Unshare,
    Waypipe,
}

impl Tool {
    const fn name(self) -> &'static str {
        match self {
            Self::Getent => "getent",
            Self::Nsenter => "nsenter",
            Self::Pasta => "pasta",
            Self::Script => "script",
            Self::Setpriv => "setpriv",
            Self::Systemctl => "systemctl",
            Self::Unshare => "unshare",
            Self::Waypipe => "waypipe",
        }
    }

    /// In the Nix store, which the container has too.
    pub fn path(self) -> Result<PathBuf> {
        Ok(Config::read()?.tools().join(self.name()))
    }

    pub fn command(self) -> Result<Command> {
        Ok(Command::new(self.path()?))
    }

    /// The same, asked to end when this program does.
    pub fn companion(self) -> Result<Command> {
        let mut command = Self::Setpriv.command()?;
        command
            .args(["--pdeathsig", "TERM", "--"])
            .arg(self.path()?);
        Ok(command)
    }
}
