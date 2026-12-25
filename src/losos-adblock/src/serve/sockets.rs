//! The sockets the forwarder listens on.

use std::io;
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::os::fd::FromRawFd;

/// The listening sockets: from systemd's socket activation, or bound here.
pub struct Sockets {
    pub udp: Vec<UdpSocket>,
    pub tcp: Vec<TcpListener>,
}

impl Sockets {
    /// Sockets systemd passed (`LISTEN_FDS`), sorted by type.
    pub fn from_systemd() -> Option<Self> {
        let pid: u32 = std::env::var("LISTEN_PID").ok()?.parse().ok()?;
        if pid != std::process::id() {
            return None;
        }
        let count: i32 = std::env::var("LISTEN_FDS").ok()?.parse().ok()?;
        let mut sockets = Self {
            udp: Vec::new(),
            tcp: Vec::new(),
        };
        for fd in 3..3 + count {
            let mut kind: libc::c_int = 0;
            let mut len = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
            // SAFETY: fd is one systemd passed us; SO_TYPE writes one int.
            let ok = unsafe {
                libc::getsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    libc::SO_TYPE,
                    (&mut kind as *mut libc::c_int).cast(),
                    &mut len,
                )
            } == 0;
            if !ok {
                continue;
            }
            // SAFETY: systemd hands over ownership of each listed fd.
            match kind {
                libc::SOCK_DGRAM => sockets.udp.push(unsafe { UdpSocket::from_raw_fd(fd) }),
                libc::SOCK_STREAM => sockets.tcp.push(unsafe { TcpListener::from_raw_fd(fd) }),
                _ => {}
            }
        }
        Some(sockets)
    }

    /// Binds UDP and TCP on `addr`, for running outside systemd.
    pub fn bind(addr: SocketAddr) -> io::Result<Self> {
        Ok(Self {
            udp: vec![UdpSocket::bind(addr)?],
            tcp: vec![TcpListener::bind(addr)?],
        })
    }

    pub(super) fn local_addrs(&self) -> Vec<SocketAddr> {
        self.udp
            .iter()
            .filter_map(|s| s.local_addr().ok())
            .chain(self.tcp.iter().filter_map(|s| s.local_addr().ok()))
            .collect()
    }
}
