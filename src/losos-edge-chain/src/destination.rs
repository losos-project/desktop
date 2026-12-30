//! Where a redirected connection was going, and whether it may go there.

use std::io;
use std::net::{SocketAddr, TcpStream};

use nix::sys::socket::sockopt::{Ip6tOriginalDst, OriginalDst};
use nix::sys::socket::{getsockopt, SockaddrIn, SockaddrIn6};

/// Where a connection the firewall redirected was going. Linux keeps it in
/// conntrack and hands it back through `SO_ORIGINAL_DST`.
///
/// # Errors
/// If the kernel knows no destination for `stream`, or `stream` has no address.
pub fn original_dst(stream: &TcpStream) -> io::Result<SocketAddr> {
    let going_to = if stream.local_addr()?.is_ipv4() {
        SocketAddr::from(SockaddrIn::from(getsockopt(stream, OriginalDst)?))
    } else {
        SocketAddr::from(SockaddrIn6::from(getsockopt(stream, Ip6tOriginalDst)?))
    };
    // Only the address and the port: an IPv6 one's flow and link are left out.
    Ok(SocketAddr::new(going_to.ip(), going_to.port()))
}

/// Whether a destination may go out through the edge. The gateway's inside
/// address, on any port, and loopback would loop back into the gateway, and
/// a connection the firewall did not redirect reads as the listener itself.
/// The gateway's uplink address is not checked here: it is private, and the
/// edge's exit lets out only public addresses.
#[must_use]
pub fn may_leave(dst: SocketAddr, listen: SocketAddr) -> bool {
    let ip = dst.ip();
    ip != listen.ip() && !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_traffic_from_looping_into_the_gateway() {
        let listen: SocketAddr = "10.152.152.10:9041".parse().unwrap();
        assert!(may_leave("93.184.215.14:443".parse().unwrap(), listen));
        assert!(!may_leave(listen, listen));
        // Any other port of the gateway's inside address, such as DNS.
        assert!(!may_leave(SocketAddr::new(listen.ip(), 53), listen));
        assert!(!may_leave("127.0.0.1:9050".parse().unwrap(), listen));
        assert!(!may_leave("0.0.0.0:80".parse().unwrap(), listen));
        assert!(!may_leave("[::1]:80".parse().unwrap(), listen));
    }
}
