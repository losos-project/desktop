//! The LosOS boxes machines this computer has, and
//! `losos-machine`, which starts and stops them.

use std::{
    process::{Command, Stdio},
    time::Duration,
};

use losos_machines::{Machine, Machines};

use crate::Error;

/// The template a LosOS boxes machine is made from, as losos-machine records it in
/// the machine's definition.
pub const MACHINE_TEMPLATE: &str = "losos-boxes";

/// How long a LosOS boxes machine started for a run has to find the box.
pub const MACHINE_WAIT: Duration = Duration::from_mins(5);

/// The LosOS boxes machines this host has, running or not.
#[must_use]
pub fn machines() -> Vec<Machine> {
    Machines::look()
        .and_then(|machines| machines.all())
        .unwrap_or_default()
        .into_iter()
        .filter(|machine| machine.template.as_deref() == Some(MACHINE_TEMPLATE))
        .collect()
}

/// Runs `losos-machine <verb> <name>`.
///
/// # Errors
/// When `losos-machine` cannot be run or fails, with the last line it printed.
pub fn machine_command(verb: &str, name: &str) -> Result<(), Error> {
    let output = Command::new("losos-machine")
        .args([verb, name])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("cannot run losos-machine: {e}")))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let last = stderr.lines().rev().find(|l| !l.trim().is_empty());
        Err(Error::new(format!(
            "losos-machine {verb} {name} failed: {}",
            last.unwrap_or("no reason given").trim()
        )))
    }
}
