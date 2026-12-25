//! Looking for edges on the networks this machine is on: the sockets of
//! the browse whose packets are losos_netd::dnssd's.

use std::net::UdpSocket;
use std::time::{Duration, Instant};

use losos_netd::dnssd;
use tracing::warn;

/// How long the browse listens for answers.
const BROWSE: Duration = Duration::from_secs(2);

/// One mDNS question for the edges on each card's network, and whatever
/// answers arrive within [`BROWSE`].
pub(super) fn browse(cards: &[(String, std::net::Ipv4Addr)]) -> Vec<losos_edge_path::Advert> {
    let mut answers = dnssd::Answers::default();
    let query = dnssd::query();
    for (name, address) in cards {
        let Ok(socket) = UdpSocket::bind((*address, 0)) else {
            continue;
        };
        if let Err(e) = socket
            .set_multicast_if_v4(address)
            .and_then(|()| socket.send_to(&query, ("224.0.0.251", 5353)).map(|_| ()))
        {
            warn!(card = name, error = %e, "cannot look for edges");
            continue;
        }
        let deadline = Instant::now() + BROWSE;
        let mut packet = [0u8; 9000];
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            if socket
                .set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .is_err()
            {
                break;
            }
            match socket.recv_from(&mut packet) {
                Ok((n, _)) => answers.read(&packet[..n]),
                Err(_) => break,
            }
        }
    }
    answers.adverts()
}

trait UdpExt {
    fn set_multicast_if_v4(&self, address: &std::net::Ipv4Addr) -> std::io::Result<()>;
}

impl UdpExt for UdpSocket {
    fn set_multicast_if_v4(&self, address: &std::net::Ipv4Addr) -> std::io::Result<()> {
        use std::os::fd::AsRawFd;
        let addr = libc::in_addr {
            s_addr: u32::from(*address).to_be(),
        };
        // SAFETY: a plain setsockopt with a local of the size passed.
        let ret = unsafe {
            libc::setsockopt(
                self.as_raw_fd(),
                libc::IPPROTO_IP,
                libc::IP_MULTICAST_IF,
                (&addr as *const libc::in_addr).cast(),
                std::mem::size_of::<libc::in_addr>() as libc::socklen_t,
            )
        };
        if ret < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}
