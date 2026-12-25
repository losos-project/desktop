//! The lock every change to the table is made under, and the count of the
//! changes made, by which a snapshot is known to be stale.

use std::io::Write;
use std::process::{Command, Stdio};

use miette::IntoDiagnostic;

const LOCK_FILE: &str = "/run/losos-machine-labels/lock";
const GENERATION_FILE: &str = "/run/losos-machine-labels/generation";

pub(super) fn with_lock(mode: &str, arguments: &[&str], input: &[u8]) -> miette::Result<()> {
    let executable = std::env::current_exe().into_diagnostic()?;
    let mut child = Command::new("flock")
        .args(["--exclusive", LOCK_FILE])
        .arg(executable)
        .arg(mode)
        .args(arguments)
        .stdin(Stdio::piped())
        .spawn()
        .into_diagnostic()?;
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(input)
        .into_diagnostic()?;
    let status = child.wait().into_diagnostic()?;
    if status.success() {
        Ok(())
    } else {
        Err(miette::miette!("{mode} exited with {status}"))
    }
}

pub(super) fn read_generation() -> miette::Result<u64> {
    match std::fs::read_to_string(GENERATION_FILE) {
        Ok(generation) => generation.parse().into_diagnostic(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error).into_diagnostic(),
    }
}

pub(super) fn advance_generation() -> miette::Result<()> {
    let generation = read_generation()?
        .checked_add(1)
        .ok_or_else(|| miette::miette!("machine generation counter overflow"))?;
    let temporary = format!("{GENERATION_FILE}.tmp");
    std::fs::write(&temporary, generation.to_string()).into_diagnostic()?;
    std::fs::rename(temporary, GENERATION_FILE).into_diagnostic()
}
