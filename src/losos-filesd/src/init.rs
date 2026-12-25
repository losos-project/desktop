//! The machine from its start to its end: PID 1, and powering off.

use std::io;
use std::process::Command;
use std::time::Duration;

use losos_filesd::MEDIA;
use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::warn;

use crate::run;

/// Writes out what the disks hold and powers the machine off; libvirt sees
/// it stop, and the host's Files sees its volumes go.
pub fn power_off() -> ! {
    // SAFETY: sync and reboot take no pointers; reboot returns only on
    // failure, which leaves nothing to do but stop.
    unsafe {
        libc::sync();
        libc::reboot(libc::LINUX_REBOOT_CMD_POWER_OFF);
    }
    std::process::exit(1)
}

/// PID 1, as in losos-netd: starts the daemon and reaps what is orphaned to
/// it, and a daemon that exits is started again after what it left is gone.
pub fn init(config: &str) -> Result<()> {
    let exe = std::env::current_exe().into_diagnostic()?;
    loop {
        let daemon = Command::new(&exe)
            .args(["daemon", config])
            .spawn()
            .into_diagnostic()
            .wrap_err("cannot start the daemon")?;
        let pid = daemon.id() as libc::pid_t;
        // Reaped by the waitpid(-1) below, with everything else.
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
        // SAFETY: plain syscalls on integers.
        unsafe { libc::kill(-1, libc::SIGKILL) };
        // SAFETY: as above.
        while unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) } > 0 {}
        // Mounts outlive their daemon; the next one mounts afresh.
        for name in std::fs::read_dir(MEDIA).into_iter().flatten().flatten() {
            run("umount", &["-l", &name.path().to_string_lossy()]);
        }
        if let Err(e) = Command::new("mdev").arg("-d").status() {
            warn!(error = %e, "cannot start mdev");
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
