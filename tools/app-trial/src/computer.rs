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
mod tests;
