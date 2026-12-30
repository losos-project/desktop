//! Running the person's own `podman` and `systemctl`.

use std::{
    ffi::OsStr,
    process::{Command, Stdio},
};

/// A program run to its end.
pub struct Tool(Command);

impl Tool {
    pub fn new<S: AsRef<OsStr>>(program: &str, args: impl IntoIterator<Item = S>) -> Self {
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::null());
        Self(command)
    }

    /// What it printed, when it succeeded.
    pub fn read(self) -> Option<String> {
        let output = self.read_bytes()?;
        Some(String::from_utf8_lossy(&output).into_owned())
    }

    /// The same for what is not text.
    pub fn read_bytes(mut self) -> Option<Vec<u8>> {
        let output = self.0.stderr(Stdio::null()).output().ok()?;
        output.status.success().then_some(output.stdout)
    }

    /// Everything it printed, on either stream.
    pub fn read_all(mut self) -> String {
        self.0.output().map_or_else(
            |_| String::new(),
            |output| {
                let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&output.stderr));
                text
            },
        )
    }

    /// Whether it succeeded, and its last line of errors when not.
    pub fn run(mut self) -> Result<(), String> {
        let name = self.0.get_program().to_string_lossy().into_owned();
        let output = self
            .0
            .output()
            .map_err(|error| format!("{name} would not run: {error}"))?;
        if output.status.success() {
            return Ok(());
        }
        let errors = String::from_utf8_lossy(&output.stderr);
        Err(errors
            .lines()
            .last()
            .map_or_else(|| format!("{name} failed"), str::to_owned))
    }
}
