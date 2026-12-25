//! PID 1: the daemon's keeper.

use std::io;
use std::time::Duration;

use miette::{IntoDiagnostic, Result, WrapErr};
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
        let pid = daemon.id() as libc::pid_t;
        // Its Child is not waited on through std: PID 1's waitpid(-1)
        // below reaps it with everything else.
        std::mem::forget(daemon);
        loop {
            let mut status = 0;
            // SAFETY: status is a valid int for waitpid to write.
            let reaped = unsafe { libc::waitpid(-1, &raw mut status, 0) };
            if reaped == pid {
                warn!(status, "the daemon exited");
                break;
            }
            if reaped < 0 && io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        // Whatever the daemon left running would hold its cards and
        // sockets; kill(-1) from PID 1 reaches every process but itself.
        // SAFETY: plain syscalls on integers.
        unsafe { libc::kill(-1, libc::SIGKILL) };
        // SAFETY: as above.
        while unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) } > 0 {}
        // mdev, which loads a device's driver as it comes, went with them.
        if let Err(e) = std::process::Command::new("mdev").arg("-d").status() {
            warn!(error = %e, "cannot start mdev");
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
