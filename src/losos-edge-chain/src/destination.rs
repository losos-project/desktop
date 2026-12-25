//! Where a redirected connection was going, and whether it may go there.

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::os::fd::AsRawFd;

/// Where a connection the firewall redirected was going. Linux keeps it in
/// conntrack and hands it back through `SO_ORIGINAL_DST`.
///
/// # Errors
/// If the kernel knows no destination for `stream`, or `stream` has no address.
pub fn original_dst(stream: &TcpStream) -> io::Result<SocketAddr> {
    // linux/netfilter_ipv4.h and linux/netfilter_ipv6/ip6_tables.h, both
    // 80; libc does not export the IPv6 one on every target.
    const SO_ORIGINAL_DST: libc::c_int = 80;
    const IP6T_SO_ORIGINAL_DST: libc::c_int = 80;
    let fd = stream.as_raw_fd();
    if stream.local_addr()?.is_ipv4() {
        // SAFETY: a zeroed sockaddr_in is a valid value, and the kernel
        // writes at most `len` bytes into it.
        let mut addr: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        let mut len = socklen::<libc::sockaddr_in>()?;
        let r = unsafe {
            libc::getsockopt(
                fd,
                libc::SOL_IP,
                SO_ORIGINAL_DST,
                (&raw mut addr).cast(),
                &raw mut len,
            )
        };
        if r != 0 {
            return Err(io::Error::last_os_error());
        }
        let ip = Ipv4Addr::from(u32::from_be(addr.sin_addr.s_addr));
        Ok(SocketAddr::new(ip.into(), u16::from_be(addr.sin_port)))
    } else {
        // SAFETY: as above, for sockaddr_in6.
        let mut addr: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
        let mut len = socklen::<libc::sockaddr_in6>()?;
        let r = unsafe {
            libc::getsockopt(
                fd,
                libc::SOL_IPV6,
                IP6T_SO_ORIGINAL_DST,
                (&raw mut addr).cast(),
                &raw mut len,
            )
        };
        if r != 0 {
            return Err(io::Error::last_os_error());
        }
        let ip = Ipv6Addr::from(addr.sin6_addr.s6_addr);
        Ok(SocketAddr::new(ip.into(), u16::from_be(addr.sin6_port)))
    }
}

/// The size of `T`, as socket calls take it.
fn socklen<T>() -> io::Result<libc::socklen_t> {
    libc::socklen_t::try_from(size_of::<T>()).map_err(io::Error::other)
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
