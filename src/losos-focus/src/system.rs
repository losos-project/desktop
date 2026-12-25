//! The system's half, which losos-focus@.service runs as root.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use miette::{bail, IntoDiagnostic};
use tracing::info;

use crate::units::{resume, systemctl};

/// The system's equivalent, which focus.nix defines and fills.
pub const SYSTEM_SLICE: &str = "losos-background.slice";
/// The units `system pause` stopped, one a line, for `resume` to start
/// again. The person's are in `$XDG_RUNTIME_DIR/losos-focus/stopped`.
pub const STOPPED: &str = "/run/losos-focus/stopped";

/// Waits until `user` has logged out. GameMode goes with their session,
/// perhaps without running `stop`, and the system's updates must not stay
/// frozen until the next boot because of it.
pub fn hold(user: &str) -> miette::Result<()> {
    let out = Command::new("id")
        .args(["-u", user])
        .output()
        .into_diagnostic()?;
    let uid = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !out.status.success() || uid.is_empty() {
        bail!("there is no account {user}");
    }
    // Removed when the last of their sessions closes. A stat every few
    // seconds is all this costs while a game runs.
    let runtime = format!("/run/user/{uid}");
    while Path::new(&runtime).exists() {
        std::thread::sleep(Duration::from_secs(5));
    }
    info!("{user} logged out");
    Ok(())
}

/// Undoes `system pause`, unless another person's focus still holds.
pub fn system_resume() -> miette::Result<()> {
    // This instance is stopping, so it is not among the active ones.
    let others = systemctl(&[
        "list-units",
        "--plain",
        "--no-legend",
        "--state=active,activating",
        "losos-focus@*.service",
    ])?;
    if let Some(other) = others.lines().find_map(|l| l.split_whitespace().next()) {
        info!("{other} still holds focus");
        return Ok(());
    }
    resume(&[], SYSTEM_SLICE, Path::new(STOPPED))
}
