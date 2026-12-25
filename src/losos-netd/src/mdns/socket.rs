//! The multicast socket: which interfaces it listens on, and which one a
//! packet came in on or leaves by.

use std::io;
use std::mem::{size_of, zeroed};
use std::net::{Ipv4Addr, UdpSocket};
use std::os::fd::{AsRawFd, FromRawFd};
use std::time::Duration;

const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const PORT: u16 = 5353;

fn check(ret: libc::c_int) -> io::Result<()> {
    if ret < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Port 5353 on every address, shared with anything else that listens
/// there, with the interface each packet came in on.
pub(super) fn socket() -> io::Result<UdpSocket> {
    // SAFETY: plain socket calls; every pointer is to a local of the size
    // passed with it.
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0);
        check(fd)?;
        let socket = UdpSocket::from_raw_fd(fd);
        let one: libc::c_int = 1;
        for option in [libc::SO_REUSEADDR, libc::SO_REUSEPORT] {
            check(libc::setsockopt(
                fd,
                libc::SOL_SOCKET,
                option,
                (&one as *const libc::c_int).cast(),
                size_of::<libc::c_int>() as libc::socklen_t,
            ))?;
        }
        check(libc::setsockopt(
            fd,
            libc::IPPROTO_IP,
            libc::IP_PKTINFO,
            (&one as *const libc::c_int).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        ))?;
        // Our own packets are not heard back.
        let zero: libc::c_int = 0;
        check(libc::setsockopt(
            fd,
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_LOOP,
            (&zero as *const libc::c_int).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        ))?;
        let ttl: libc::c_int = 255;
        check(libc::setsockopt(
            fd,
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_TTL,
            (&ttl as *const libc::c_int).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        ))?;
        let mut addr: libc::sockaddr_in = zeroed();
        addr.sin_family = libc::AF_INET as libc::sa_family_t;
        addr.sin_port = PORT.to_be();
        check(libc::bind(
            fd,
            (&addr as *const libc::sockaddr_in).cast(),
            size_of::<libc::sockaddr_in>() as libc::socklen_t,
        ))?;
        socket.set_read_timeout(Some(Duration::from_secs(1)))?;
        Ok(socket)
    }
}

pub(super) fn membership(socket: &UdpSocket, index: i32, join: bool) -> io::Result<()> {
    // SAFETY: as in socket().
    unsafe {
        let mut request: libc::ip_mreqn = zeroed();
        request.imr_multiaddr.s_addr = u32::from(GROUP).to_be();
        request.imr_ifindex = index;
        check(libc::setsockopt(
            socket.as_raw_fd(),
            libc::IPPROTO_IP,
            if join {
                libc::IP_ADD_MEMBERSHIP
            } else {
                libc::IP_DROP_MEMBERSHIP
            },
            (&request as *const libc::ip_mreqn).cast(),
            size_of::<libc::ip_mreqn>() as libc::socklen_t,
        ))
    }
}

/// Receives one packet: its bytes and the interface it came in on.
pub(super) fn receive(socket: &UdpSocket, buf: &mut [u8]) -> io::Result<(usize, i32)> {
    // SAFETY: msghdr points at buf and a control buffer, both locals that
    // outlive the call, with their sizes.
    unsafe {
        let mut iov = libc::iovec {
            iov_base: buf.as_mut_ptr().cast(),
            iov_len: buf.len(),
        };
        let mut control = [0u8; 64];
        let mut message: libc::msghdr = zeroed();
        message.msg_iov = &mut iov;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = control.len() as _;
        let n = libc::recvmsg(socket.as_raw_fd(), &mut message, 0);
        if n < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut cmsg = libc::CMSG_FIRSTHDR(&message);
        while !cmsg.is_null() {
            if (*cmsg).cmsg_level == libc::IPPROTO_IP && (*cmsg).cmsg_type == libc::IP_PKTINFO {
                let info = libc::CMSG_DATA(cmsg)
                    .cast::<libc::in_pktinfo>()
                    .read_unaligned();
                return Ok((n as usize, info.ipi_ifindex));
            }
            cmsg = libc::CMSG_NXTHDR(&message, cmsg);
        }
        Ok((n as usize, 0))
    }
}

pub(super) fn send_on(socket: &UdpSocket, index: i32, packet: &[u8]) -> io::Result<()> {
    // SAFETY: as in socket().
    unsafe {
        let mut request: libc::ip_mreqn = zeroed();
        request.imr_ifindex = index;
        check(libc::setsockopt(
            socket.as_raw_fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_IF,
            (&request as *const libc::ip_mreqn).cast(),
            size_of::<libc::ip_mreqn>() as libc::socklen_t,
        ))?;
    }
    socket.send_to(packet, (GROUP, PORT)).map(|_| ())
}
