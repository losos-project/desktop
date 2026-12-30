//! Other programs, and what they say.

use std::process::Command;

use crate::Failure;

/// Runs programs to their end.
pub struct Program;

impl Program {
    /// What it prints, when it does well.
    pub fn output(command: &mut Command) -> Result<Vec<u8>, Failure> {
        let out = command
            .output()
            .map_err(|error| format!("{}: {error}", command.get_program().display()))?;
        if out.status.success() {
            return Ok(out.stdout);
        }
        let said = String::from_utf8_lossy(&out.stderr);
        let said: Vec<_> = said.lines().rev().take(3).collect();
        let said: Vec<_> = said.into_iter().rev().collect();
        Err(format!("{command:?}: {} {}", out.status, said.join(" / ")).into())
    }

    /// The same, as text without the last line's end.
    pub fn text(command: &mut Command) -> Result<String, Failure> {
        Ok(String::from_utf8(Self::output(command)?)?
            .trim_end()
            .to_owned())
    }
}
