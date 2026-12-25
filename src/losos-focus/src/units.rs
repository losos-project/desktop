//! Pausing a slice and the units given with it, and undoing that, through
//! systemctl.

use std::path::Path;
use std::process::Command;

use miette::{bail, IntoDiagnostic, WrapErr};
use tracing::{info, warn};

/// Freezes `slice` and stops those of `units` that are running, adding
/// them to `record` so a second person's focus does not forget the
/// first's.
pub fn pause(scope: &[&str], slice: &str, units: &[&str], record: &Path) -> miette::Result<()> {
    freeze(scope, slice)?;
    if units.is_empty() {
        return Ok(());
    }
    let mut show = scope.to_vec();
    show.extend(["show", "-p", "Id,ActiveState"]);
    show.extend_from_slice(units);
    let running = losos_focus::running(&systemctl(&show)?);
    if running.is_empty() {
        return Ok(());
    }
    // Recorded before stopping, so a stop cut short is still undone.
    let mut stopped = std::fs::read_to_string(record).unwrap_or_default();
    for unit in &running {
        stopped.push_str(unit);
        stopped.push('\n');
    }
    if let Some(dir) = record.parent() {
        std::fs::create_dir_all(dir).into_diagnostic()?;
    }
    std::fs::write(record, stopped).into_diagnostic()?;
    let mut stop = scope.to_vec();
    stop.push("stop");
    stop.extend(running.iter().map(String::as_str));
    systemctl(&stop)?;
    info!("stopped {}", running.join(" "));
    Ok(())
}

/// Thaws `slice` and starts again what `pause` recorded.
pub fn resume(scope: &[&str], slice: &str, record: &Path) -> miette::Result<()> {
    let mut thaw = scope.to_vec();
    thaw.extend(["thaw", slice]);
    if let Err(e) = systemctl(&thaw) {
        warn!("{e:?}");
    }
    let stopped = std::fs::read_to_string(record).unwrap_or_default();
    let units: Vec<&str> = stopped.lines().filter(|l| !l.is_empty()).collect();
    if !units.is_empty() {
        let mut start = scope.to_vec();
        start.extend(["--no-block", "start"]);
        start.extend_from_slice(&units);
        systemctl(&start)?;
        info!("started {} again", units.join(" "));
    }
    let _ = std::fs::remove_file(record);
    Ok(())
}

/// Starts `slice` if nothing has yet, since systemd freezes only an active
/// unit and a slice is inactive until something runs in it, then freezes
/// it, so what starts in it from now on waits too.
fn freeze(scope: &[&str], slice: &str) -> miette::Result<()> {
    let mut start = scope.to_vec();
    start.extend(["start", slice]);
    systemctl(&start)?;
    let mut freeze = scope.to_vec();
    freeze.extend(["freeze", slice]);
    systemctl(&freeze).map(drop)
}

pub fn state(scope: &[&str], unit: &str, property: &str) -> String {
    let mut args = scope.to_vec();
    args.extend(["show", "--value", "-p", property, unit]);
    systemctl(&args)
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|e| format!("{e}"))
}

pub fn systemctl(args: &[&str]) -> miette::Result<String> {
    let out = Command::new("systemctl")
        .args(args)
        .output()
        .into_diagnostic()
        .wrap_err("cannot run systemctl")?;
    if !out.status.success() {
        bail!(
            "systemctl {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
