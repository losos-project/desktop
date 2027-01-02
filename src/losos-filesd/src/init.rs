//! The machine from its start to its end: PID 1, and powering off.

use std::process::Command;
use std::time::Duration;

use losos_filesd::MEDIA;
use miette::{IntoDiagnostic, Result, WrapErr};
use rustix::io::Errno;
use rustix::process::{kill_process_group, waitpid, Pid, Signal, WaitOptions};
use rustix::system::{reboot, RebootCommand};
use tracing::warn;

use crate::run;

/// Writes out what the disks hold and powers the machine off; its unit sees
/// it stop, and the host's Files sees its volumes go.
pub fn power_off() -> ! {
    rustix::fs::sync();
    // It returns only on failure, which leaves nothing to do but stop.
    let _ = reboot(RebootCommand::PowerOff);
    std::process::exit(1)
}

/// PID 1, as in losos-netd: starts the daemon and reaps what is orphaned to
/// it, and a daemon that exits is started again after what it left is gone.
pub fn init(config: &str) -> Result<()> {
    let exe = std::env::current_exe().into_diagnostic()?;
    let mut pause = Duration::ZERO;
    loop {
        // In the background, until the next round ends it with the rest.
        if !run("acpid", &["-l", "/dev/console"]) {
            warn!("nothing hears the power button");
        }
        std::thread::sleep(pause);
        pause = Duration::from_secs(2);
        let daemon = Command::new(&exe)
            .args(["daemon", config])
            .spawn()
            .into_diagnostic()
            .wrap_err("cannot start the daemon")?;
        let pid = Pid::from_child(&daemon);
        // Reaped by the waitpid(-1) below, with everything else.
        std::mem::forget(daemon);
        loop {
            match waitpid(None, WaitOptions::empty()) {
                Ok(Some((reaped, status))) if reaped == pid => {
                    warn!(status = status.as_raw(), "the daemon exited");
                    break;
                }
                Ok(_) | Err(Errno::INTR) => {}
                Err(_) => std::thread::sleep(Duration::from_secs(1)),
            }
        }
        // "Group 1" is kill(-1), every process but PID 1 itself.
        let _ = kill_process_group(Pid::INIT, Signal::KILL);
        while let Ok(Some(_)) = waitpid(None, WaitOptions::NOHANG) {}
        // Mounts outlive their daemon; the next one mounts afresh.
        for name in std::fs::read_dir(MEDIA).into_iter().flatten().flatten() {
            run("umount", &["-l", &name.path().to_string_lossy()]);
        }
        if let Err(e) = Command::new("mdev").arg("-d").status() {
            warn!(error = %e, "cannot start mdev");
        }
    }
}
