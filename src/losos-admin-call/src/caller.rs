//! Who made a call, and whether polkit lets them have it.

use std::{
    os::unix::net::UnixStream,
    process::{Command, Stdio},
};

use miette::{miette, IntoDiagnostic, Result, WrapErr};
use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};

/// The process at the other end of a socket, as the kernel knows it.
pub struct Caller {
    pid: i32,
    pub uid: u32,
}

impl Caller {
    pub fn of(stream: &UnixStream) -> Result<Self> {
        let peer = getsockopt(stream, PeerCredentials)
            .into_diagnostic()
            .wrap_err("cannot ask who connected")?;
        Ok(Self {
            pid: peer.pid(),
            uid: peer.uid(),
        })
    }

    /// Whether polkit lets this process do `action`, after its session's
    /// agent has asked for an administrator's password when it must.
    pub fn may(&self, action: &str) -> Result<bool> {
        if self.uid == 0 {
            return Ok(true);
        }
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", self.pid))
            .into_diagnostic()
            .wrap_err("the caller is gone")?;
        let started = Self::start_time(&stat).ok_or_else(|| miette!("the caller is gone"))?;
        Command::new("pkcheck")
            .args(["--action-id", action, "--allow-user-interaction"])
            .arg("--process")
            .arg(format!("{},{started},{}", self.pid, self.uid))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .into_diagnostic()
            .wrap_err("cannot run pkcheck")
            .map(|status| status.success())
    }

    /// When a process started, field 22 of its /proc stat, which pins the
    /// pid polkit is asked about to this process and not a later one.
    fn start_time(stat: &str) -> Option<&str> {
        // The command name is in parentheses and may hold spaces and more
        // parentheses.
        let (_, after) = stat.rsplit_once(") ")?;
        after.split(' ').nth(19)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_time_is_found_past_any_name() {
        let fields: Vec<String> = (3..=52).map(|n| n.to_string()).collect();
        for name in ["losos-vpn", "a) b (c"] {
            let stat = format!("7 ({name}) {}", fields.join(" "));
            assert_eq!(Caller::start_time(&stat), Some("22"));
        }
        assert_eq!(Caller::start_time("7"), None);
    }

    #[test]
    fn the_caller_is_who_connected() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let caller = Caller::of(&ours).unwrap();
        assert_eq!(caller.pid, i32::try_from(std::process::id()).unwrap());
    }
}
