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

/// The size of a `T` as the kernel's calls take it.
fn length_of<T>() -> io::Result<libc::socklen_t> {
    libc::socklen_t::try_from(size_of::<T>()).map_err(io::Error::other)
}

/// Sets one of `socket`'s options to `value`, the C type the option takes.
pub fn set_option<T>(
    socket: &UdpSocket,
    level: libc::c_int,
    option: libc::c_int,
    value: &T,
) -> io::Result<()> {
    let length = length_of::<T>()?;
    // SAFETY: the kernel reads `length` bytes from `value`, which is as long.
    check(unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            level,
            option,
            std::ptr::from_ref(value).cast(),
            length,
        )
    })
}

/// Port 5353 on every address, shared with anything else that listens
/// there, with the interface each packet came in on.
pub(super) fn socket() -> io::Result<UdpSocket> {
    let (on, off, ttl): (libc::c_int, libc::c_int, libc::c_int) = (1, 0, 255);
    // SAFETY: a plain socket call, whose descriptor nothing else owns.
    let socket = unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0);
        check(fd)?;
        UdpSocket::from_raw_fd(fd)
    };
    set_option(&socket, libc::SOL_SOCKET, libc::SO_REUSEADDR, &on)?;
    set_option(&socket, libc::SOL_SOCKET, libc::SO_REUSEPORT, &on)?;
    set_option(&socket, libc::IPPROTO_IP, libc::IP_PKTINFO, &on)?;
    // Our own packets are not heard back.
    set_option(&socket, libc::IPPROTO_IP, libc::IP_MULTICAST_LOOP, &off)?;
    set_option(&socket, libc::IPPROTO_IP, libc::IP_MULTICAST_TTL, &ttl)?;
    let family = libc::sa_family_t::try_from(libc::AF_INET).map_err(io::Error::other)?;
    let length = length_of::<libc::sockaddr_in>()?;
    // SAFETY: the address is a local of the size passed with it.
    unsafe {
        let mut addr: libc::sockaddr_in = zeroed();
        addr.sin_family = family;
        addr.sin_port = PORT.to_be();
        check(libc::bind(
            socket.as_raw_fd(),
            (&raw const addr).cast(),
            length,
        ))?;
    }
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    Ok(socket)
}

/// `address` on the interface `index`, as the multicast options take it.
fn group_on(address: Ipv4Addr, index: i32) -> libc::ip_mreqn {
    libc::ip_mreqn {
        imr_multiaddr: libc::in_addr {
            s_addr: u32::from(address).to_be(),
        },
        imr_address: libc::in_addr { s_addr: 0 },
        imr_ifindex: index,
    }
}

pub(super) fn membership(socket: &UdpSocket, index: i32, join: bool) -> io::Result<()> {
    let option = if join {
        libc::IP_ADD_MEMBERSHIP
    } else {
        libc::IP_DROP_MEMBERSHIP
    };
    set_option(socket, libc::IPPROTO_IP, option, &group_on(GROUP, index))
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
        message.msg_iov = &raw mut iov;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = control.len() as _;
        let n = libc::recvmsg(socket.as_raw_fd(), &raw mut message, 0);
        let n = usize::try_from(n).map_err(|_| io::Error::last_os_error())?;
        let mut cmsg = libc::CMSG_FIRSTHDR(&raw const message);
        while !cmsg.is_null() {
            if (*cmsg).cmsg_level == libc::IPPROTO_IP && (*cmsg).cmsg_type == libc::IP_PKTINFO {
                let info = libc::CMSG_DATA(cmsg)
                    .cast::<libc::in_pktinfo>()
                    .read_unaligned();
                return Ok((n, info.ipi_ifindex));
            }
            cmsg = libc::CMSG_NXTHDR(&raw const message, cmsg);
        }
        Ok((n, 0))
    }
}

pub(super) fn send_on(socket: &UdpSocket, index: i32, packet: &[u8]) -> io::Result<()> {
    let interface = group_on(Ipv4Addr::UNSPECIFIED, index);
    set_option(socket, libc::IPPROTO_IP, libc::IP_MULTICAST_IF, &interface)?;
    socket.send_to(packet, (GROUP, PORT)).map(|_| ())
}
