//! The password of an encrypted drive.

use std::fmt;
use std::io::{self, BufRead as _, IsTerminal as _};
use std::process::{Command, Stdio};

use miette::{bail, IntoDiagnostic, Result, WrapErr};

/// What unlocks a drive: a password, or `BitLocker`'s recovery key.
pub struct Password(String);

impl Password {
    /// Asks for the password of `drive` in a terminal, or reads the first
    /// line that is piped in.
    ///
    /// # Errors
    /// None was given.
    pub fn of(drive: &str) -> Result<Self> {
        let mut line = String::new();
        if io::stdin().is_terminal() {
            let asked = Command::new("systemd-ask-password")
                .arg(format!("Password of {drive}:"))
                .stdin(Stdio::inherit())
                .stderr(Stdio::inherit())
                .output()
                .into_diagnostic()
                .wrap_err("cannot run systemd-ask-password")?;
            line = String::from_utf8(asked.stdout).into_diagnostic()?;
        } else {
            io::stdin()
                .lock()
                .read_line(&mut line)
                .into_diagnostic()
                .wrap_err("cannot read the password")?;
        }
        let password = line.trim_end_matches(['\r', '\n']);
        if password.is_empty() {
            bail!("{drive} is encrypted and needs its password");
        }
        Ok(Self(format!("{password}\n")))
    }

    /// It as a line, which is how the machine is told it.
    #[must_use]
    pub fn line(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// Says nothing of what it is.
impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password")
    }
}
