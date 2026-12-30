//! The computer that the apps are opened on.

use std::{net::UdpSocket, os::unix::fs::PermissionsExt, path::Path, time::Duration};

use crate::Failure;

/// What a LosOS PC has and an app gets its network through. Without it many
/// apps show no window, and the launcher would get the blame.
pub struct Computer<'a> {
    tun: &'a Path,
    /// systemd-resolved, which the launcher passes an app's lookups on to.
    resolver: &'a str,
}

impl Default for Computer<'_> {
    fn default() -> Self {
        Self {
            tun: Path::new("/dev/net/tun"),
            resolver: "127.0.0.53:53",
        }
    }
}

impl Computer<'_> {
    /// Fails, with what is missing, unless apps can have a network here.
    pub fn check(&self) -> Result<(), Failure> {
        let Self { tun, resolver } = self;
        let rights = tun.metadata().map(|about| about.permissions().mode());
        if !rights.is_ok_and(|rights| rights & 0o006 == 0o006) {
            return Err(format!("not every account may open {}", tun.display()).into());
        }
        self.resolves()
            .map_err(|error| format!("no name is found through {resolver}: {error}").into())
    }

    /// Asks for flathub.org's address, whatever it is.
    fn resolves(&self) -> std::io::Result<()> {
        let question = b"\x4c\x4f\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\
            \x07flathub\x03org\x00\x00\x01\x00\x01";
        let socket = UdpSocket::bind("127.0.0.1:0")?;
        socket.set_read_timeout(Some(Duration::from_secs(10)))?;
        socket.connect(self.resolver)?;
        socket.send(question)?;
        let mut answer = [0; 512];
        let length = socket.recv(&mut answer)?;
        // The last half byte of the flags is 0 when there is no error.
        if length > 12 && answer[3] % 16 == 0 {
            Ok(())
        } else {
            Err(std::io::Error::other("it answers with an error"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a resolver that answers with `flags` makes of the check.
    fn checked(tun: &str, flags: u8) -> Result<(), String> {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let resolver = server.local_addr().unwrap().to_string();
        let answers = std::thread::spawn(move || {
            server.set_read_timeout(Some(Duration::from_secs(2)))?;
            let mut asked = [0; 512];
            let (length, from) = server.recv_from(&mut asked)?;
            asked[3] = flags;
            server.send_to(&asked[..length], from)
        });
        let tun = Path::new(tun);
        let resolver = &resolver;
        let checked = Computer { tun, resolver }.check();
        drop(answers.join());
        checked.map_err(|error| error.to_string())
    }

    #[test]
    fn apps_need_a_network() {
        assert_eq!(checked("/dev/null", 0x80), Ok(()));
        let error = checked("/dev/null", 0x82).unwrap_err();
        assert!(error.starts_with("no name is found"), "{error}");
        let error = checked("/proc/self/environ", 0x80).unwrap_err();
        assert!(error.starts_with("not every account"), "{error}");
    }
}
