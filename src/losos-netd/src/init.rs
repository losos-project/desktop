//! PID 1: the daemon's keeper.

use std::time::Duration;

use miette::{IntoDiagnostic, Result, WrapErr};
use rustix::io::Errno;
use rustix::process::{kill_process_group, waitpid, Pid, Signal, WaitOptions};
use tracing::{info, warn};

/// PID 1. Everything the daemon starts is its child, and the daemon needs
/// to wait for those itself to see them exit, so the daemon is not PID 1:
/// PID 1 only starts it and reaps what is orphaned to it. A daemon that
/// exits takes what it started with it, and starts again, so a fault in it
/// costs the machine a few seconds of network rather than the machine.
pub fn init(config: &str) -> Result<()> {
    let exe = std::env::current_exe().into_diagnostic()?;
    loop {
        info!("starting the daemon");
        let daemon = std::process::Command::new(&exe)
            .args(["daemon", config])
            .spawn()
            .into_diagnostic()
            .wrap_err("cannot start the daemon")?;
        let pid = Pid::from_child(&daemon);
        // Its Child is not waited on through std: PID 1's waitpid(-1)
        // below reaps it with everything else.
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
        // Whatever the daemon left running would hold its cards and
        // sockets. "Group 1" is kill(-1), every process but PID 1 itself.
        let _ = kill_process_group(Pid::INIT, Signal::KILL);
        while let Ok(Some(_)) = waitpid(None, WaitOptions::NOHANG) {}
        // mdev, which loads a device's driver as it comes, went with them.
        if let Err(e) = std::process::Command::new("mdev").arg("-d").status() {
            warn!(error = %e, "cannot start mdev");
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
