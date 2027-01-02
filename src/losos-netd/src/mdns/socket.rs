//! The multicast socket: which interfaces it listens on, and which one a
//! packet came in on or leaves by.

use std::io::{self, IoSliceMut};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::os::fd::AsRawFd;
use std::time::Duration;

use nix::sys::socket::sockopt::{
    IpMulticastLoop, IpMulticastTtl, Ipv4PacketInfo, ReuseAddr, ReusePort,
};
use nix::sys::socket::{
    bind, recvmsg, setsockopt, AddressFamily, ControlMessageOwned, MsgFlags, SockFlag, SockType,
    SockaddrIn,
};
use rustix::net::sockopt::{
    set_ip_add_membership_with_ifindex, set_ip_drop_membership_with_ifindex,
    set_ip_multicast_if_with_ifindex,
};

const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const PORT: u16 = 5353;

/// Port 5353 on every address, shared with anything else that listens
/// there, with the interface each packet came in on.
pub(super) fn socket() -> io::Result<UdpSocket> {
    let socket = nix::sys::socket::socket(
        AddressFamily::Inet,
        SockType::Datagram,
        SockFlag::SOCK_CLOEXEC,
        None,
    )?;
    setsockopt(&socket, ReuseAddr, &true)?;
    setsockopt(&socket, ReusePort, &true)?;
    setsockopt(&socket, Ipv4PacketInfo, &true)?;
    // Our own packets are not heard back.
    setsockopt(&socket, IpMulticastLoop, &false)?;
    setsockopt(&socket, IpMulticastTtl, &255)?;
    let address = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT);
    bind(socket.as_raw_fd(), &SockaddrIn::from(address))?;
    let socket = UdpSocket::from(socket);
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    Ok(socket)
}

/// Joins or leaves the mDNS group on the interface `index`.
pub(super) fn membership(socket: &UdpSocket, index: u32, join: bool) -> io::Result<()> {
    let any = Ipv4Addr::UNSPECIFIED;
    if join {
        set_ip_add_membership_with_ifindex(socket, &GROUP, &any, index)?;
    } else {
        set_ip_drop_membership_with_ifindex(socket, &GROUP, &any, index)?;
    }
    Ok(())
}

/// Receives one packet: its bytes, the interface it came in on, which is 0 if
/// the kernel did not say, and who sent it.
pub(super) fn receive(socket: &UdpSocket, buf: &mut [u8]) -> io::Result<(usize, u32, Ipv4Addr)> {
    let mut parts = [IoSliceMut::new(buf)];
    let mut control = [0u8; 64];
    let message = recvmsg::<SockaddrIn>(
        socket.as_raw_fd(),
        &mut parts,
        Some(&mut control),
        MsgFlags::empty(),
    )?;
    let index = message.cmsgs().ok().and_then(|mut controls| {
        controls.find_map(|control| match control {
            ControlMessageOwned::Ipv4PacketInfo(info) => u32::try_from(info.ipi_ifindex).ok(),
            _ => None,
        })
    });
    let sender = message
        .address
        .map_or(Ipv4Addr::UNSPECIFIED, |address| address.ip());
    Ok((message.bytes, index.unwrap_or(0), sender))
}

/// Sends `packet` to the mDNS group from the interface `index`.
pub(super) fn send_on(socket: &UdpSocket, index: u32, packet: &[u8]) -> io::Result<()> {
    let any = Ipv4Addr::UNSPECIFIED;
    set_ip_multicast_if_with_ifindex(socket, &any, &any, index)?;
    socket.send_to(packet, (GROUP, PORT)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, as every socket here shares the one port.
    #[test]
    fn a_packet_tells_the_interface_it_came_in_on() {
        let loopback = nix::net::if_::if_nametoindex("lo").unwrap();
        let receiver = socket().unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut buf = [0u8; 9000];

        membership(&receiver, loopback, true).unwrap();
        // The kernel keeps count by interface, so a second time is refused.
        assert!(membership(&receiver, loopback, true).is_err());
        send_on(&sender, loopback, b"an answer").unwrap();
        let sent = (9, loopback, Ipv4Addr::LOCALHOST);
        assert_eq!(receive(&receiver, &mut buf).unwrap(), sent);
        assert_eq!(&buf[..9], b"an answer");

        // The reflector takes a second without a packet as a quiet network.
        membership(&receiver, loopback, false).unwrap();
        let quiet = receive(&receiver, &mut buf).unwrap_err();
        assert_eq!(quiet.kind(), io::ErrorKind::WouldBlock);
        assert!(membership(&receiver, loopback, false).is_err());
    }
}
