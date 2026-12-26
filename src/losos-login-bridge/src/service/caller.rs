//! Who is asking, and whether polkit lets them.

use std::{
    io,
    os::unix::net::UnixStream,
    process::{Command, Stdio},
};

use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};

use crate::Error;

/// The polkit action a join or a leave needs.
pub const ACTION: &str = "org.losos.login-bridge.join";

/// The process at the other end of `stream`: its pid and uid.
fn peer(stream: &UnixStream) -> Result<(i32, u32), Error> {
    let peer = getsockopt(stream, PeerCredentials).map_err(io::Error::from)?;
    Ok((peer.pid(), peer.uid()))
}

/// The process's start time, field 22 of /proc/<pid>/stat, which pins
/// the pid polkit is asked about to this process and not a later one.
fn start_time(pid: i32) -> Option<String> {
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
        // Only the shape matters: this process's own stat, which is also the
        // one at the other end of its own socket.
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let (me, _) = peer(&ours).unwrap();
        assert_eq!(u32::try_from(me), Ok(std::process::id()));
        assert!(start_time(me).is_some_and(|t| t.chars().all(|c| c.is_ascii_digit())));
    }
}
