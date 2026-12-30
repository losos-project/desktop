//! Running another program.

use std::{
    io::Write,
    process::{Command, Stdio},
};

use crate::{Error, Result};

/// A program on the `PATH` the package gives this one.
pub struct Tool;

impl Tool {
    /// Runs `program`, and gives what it printed.
    ///
    /// # Errors
    /// It failed; the error is what it said.
    pub fn run(program: &str, arguments: &[&str]) -> Result<String> {
        let done = Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .map_err(Error::file(program))?;
        if done.status.success() {
            return Ok(String::from_utf8_lossy(&done.stdout).trim().to_owned());
        }
        let said = String::from_utf8_lossy(&done.stderr);
        Err(Error::Program(format!("{program}: {}", said.trim())))
    }

    /// Runs `program` with `input` to read.
    ///
    /// # Errors
    /// It failed; the error is what it said.
    pub fn tell(program: &str, arguments: &[&str], input: &str) -> Result<()> {
        let mut child = Command::new(program)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(Error::file(program))?;
        if let Some(mut to) = child.stdin.take() {
            to.write_all(input.as_bytes())
                .map_err(Error::file(program))?;
        }
        let done = child.wait_with_output().map_err(Error::file(program))?;
        if done.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&done.stderr);
        Err(Error::Program(format!("{program}: {}", said.trim())))
    }

    /// The same, where failing means that there is nothing to do.
    pub fn attempt(program: &str, arguments: &[&str]) {
        if let Err(error) = Tool::run(program, arguments) {
            tracing::debug!("{error}");
        }
    }
}
