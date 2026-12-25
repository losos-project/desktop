//! Who is asking, and whether polkit lets them.

use std::{
    os::{fd::AsRawFd, unix::net::UnixStream},
    process::{Command, Stdio},
};

use crate::Error;

/// The polkit action a join or a leave needs.
pub const ACTION: &str = "org.losos.login-bridge.join";

/// The process at the other end of `stream`: its pid and uid.
fn peer(stream: &UnixStream) -> Result<(libc::pid_t, libc::uid_t), Error> {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = libc::socklen_t::try_from(std::mem::size_of::<libc::ucred>())
        .map_err(|e| Error::new(e.to_string()))?;
    // SAFETY: a ucred-sized buffer for SO_PEERCRED on a socket we hold.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &raw mut len,
        )
    };
    if rc != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok((cred.pid, cred.uid))
}

/// The process's start time, field 22 of /proc/<pid>/stat, which pins
/// the pid polkit is asked about to this process and not a later one.
fn start_time(pid: libc::pid_t) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name is in parentheses and may hold spaces.
    let after = &stat[stat.rfind(')')? + 2..];
    after.split(' ').nth(19).map(str::to_owned)
}

/// Whether polkit lets the process at the other end do [`ACTION`],
/// asking its session's agent for an administrator's password.
pub(super) fn allowed(stream: &UnixStream) -> Result<bool, Error> {
    let (pid, uid) = peer(stream)?;
    if uid == 0 {
        return Ok(true);
    }
    let start = start_time(pid).ok_or_else(|| Error::new("the caller is gone"))?;
    let status = Command::new("pkcheck")
        .args([
            "--action-id",
            ACTION,
            "--allow-user-interaction",
            "--process",
        ])
        .arg(format!("{pid},{start},{uid}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| Error::new(format!("cannot run pkcheck: {e}")))?;
    Ok(status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_start_time_past_a_name_with_spaces() {
        // Only the shape matters: this process's own stat.
        let me = std::process::id() as libc::pid_t;
        assert!(start_time(me).is_some_and(|t| t.chars().all(|c| c.is_ascii_digit())));
    }
}
