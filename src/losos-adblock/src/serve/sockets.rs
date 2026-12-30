//! The sockets the forwarder listens on.

use std::io;
use std::net::{SocketAddr, TcpListener, UdpSocket};

use listenfd::ListenFd;

/// The listening sockets: from systemd's socket activation, or bound here.
pub struct Sockets {
    pub udp: Vec<UdpSocket>,
    pub tcp: Vec<TcpListener>,
}

impl Sockets {
    /// Sockets systemd passed (`LISTEN_FDS`), sorted by type. Call it before
    /// any thread starts: it takes the variables out of the environment.
    pub fn from_systemd() -> Option<Self> {
        let pid: u32 = std::env::var("LISTEN_PID").ok()?.parse().ok()?;
        if pid != std::process::id() {
            return None;
        }
        // Its own check lets a missing LISTEN_PID pass, so ours comes first.
        let mut passed = ListenFd::from_env();
        if passed.len() == 0 {
            return None;
        }
        let mut sockets = Self {
            udp: Vec::new(),
            tcp: Vec::new(),
        };
        // A socket of another type is left where it is.
        for index in 0..passed.len() {
            if let Ok(Some(udp)) = passed.take_udp_socket(index) {
                sockets.udp.push(udp);
            } else if let Ok(Some(tcp)) = passed.take_tcp_listener(index) {
                sockets.tcp.push(tcp);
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
