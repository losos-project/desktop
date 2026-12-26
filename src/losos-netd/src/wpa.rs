//! `wpa_supplicant`, which does Wi-Fi's scanning and handshakes here as it
//! did under NetworkManager on the host, spoken to over its control
//! socket, and what it says read into what nmcli would print.

mod scan;

use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

pub use scan::{channel, parse_scan, quality, security, unescape, AccessPoint};

/// Where `wpa_supplicant` puts a control socket per interface (`-C`).
pub const CONTROL_DIR: &str = "/run/wpa_supplicant";

/// A connection to one interface's `wpa_supplicant`.
pub struct Control {
    socket: UnixDatagram,
    local: PathBuf,
}

impl Control {
    /// Connects to `interface`'s control socket from a socket of our own,
    /// which `wpa_supplicant` answers to.
    ///
    /// # Errors
    /// When either socket cannot be used: `wpa_supplicant` is not running.
    pub fn open(interface: &str) -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let local = PathBuf::from(format!(
            "/run/losos-netd/wpa-{interface}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_file(&local);
        let socket = UnixDatagram::bind(&local)?;
        socket.connect(Path::new(CONTROL_DIR).join(interface))?;
        socket.set_read_timeout(Some(Duration::from_secs(5)))?;
        Ok(Self { socket, local })
    }

    /// Sends `command` and returns the reply.
    ///
    /// # Errors
    /// When it cannot be sent, or no reply comes within five seconds.
    pub fn request(&self, command: &str) -> io::Result<String> {
        self.socket.send(command.as_bytes())?;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = self.socket.recv(&mut buf)?;
            let reply = String::from_utf8_lossy(&buf[..n]).into_owned();
            // An event that slipped in before the reply; this socket is not
            // attached, so it is rare, and never the answer.
            if reply.starts_with('<') {
                continue;
            }
            return Ok(reply);
        }
    }

    /// Sends `command`, which answers OK or FAIL.
    ///
    /// # Errors
    /// When there is no reply, or it is not OK.
    pub fn ok(&self, command: &str) -> io::Result<()> {
        let reply = self.request(command)?;
        if reply.trim() == "OK" {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "wpa_supplicant: {} for {}",
                reply.trim(),
                command.split_whitespace().next().unwrap_or(command)
            )))
        }
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.local);
    }
}

/// `STATUS`'s `key=value` lines, the value of `key`.
#[must_use]
pub fn status_value<'a>(status: &'a str, key: &str) -> Option<&'a str> {
    status
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_status() {
        let status = "bssid=aa:bb\nfreq=2437\nssid=Home\nid=0\nwpa_state=COMPLETED\n";
        assert_eq!(status_value(status, "wpa_state"), Some("COMPLETED"));
        assert_eq!(status_value(status, "id"), Some("0"));
        assert_eq!(status_value(status, "nope"), None);
    }
}
