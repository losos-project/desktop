//! What an app finds on the local network by asking everyone there.

mod name;
mod question;
mod record;
mod resolved;

use std::io::{Read, Result};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rustix::net::sockopt::{
    set_ip_add_membership, set_ip_multicast_ttl, set_socket_reuseaddr, set_socket_reuseport,
};
use rustix::net::{AddressFamily, SocketFlags, SocketType, bind, socket_with};

use crate::files::Files;
use question::{Asked, Kind};
use record::Record;
use resolved::{Lookup, Resolved};

/// Answers an app's mDNS questions with what this computer's resolved finds.
/// `pasta` drops the answers of the network: they come from other addresses
/// than the group the app asks. So this listens in the app's network and
/// nobody on the local network has a way to it, or to the app.
#[derive(Debug)]
pub struct Nearby(UdpSocket);

impl Nearby {
    /// Where every program on a network hears mDNS.
    const fn group() -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353)
    }

    /// Questions at work at a time. Those beyond are lost, as on a network.
    const fn most() -> usize {
        16
    }

    /// Listens in the network of the program that calls this, and hands that
    /// over to the launcher at `door`.
    pub fn hand_over(door: &UnixStream) -> Result<()> {
        match Self::listen() {
            Ok(socket) => Files::send(door, &[1], &[socket]),
            Err(error) => {
                tracing::warn!(%error, "the app finds no devices on the network");
                Files::send(door, &[0], &[] as &[UdpSocket])
            }
        }
    }

    /// What [`Self::hand_over`] sent.
    pub fn take(door: &UnixStream) -> Result<Option<Self>> {
        let mut files = Files::from(door);
        files.read_exact(&mut [0])?;
        let socket = files.received().pop().map(UdpSocket::from);
        Ok(socket.map(Self))
    }

    /// Apps listen there too, beside this.
    fn listen() -> Result<UdpSocket> {
        let flags = SocketFlags::CLOEXEC;
        let socket = socket_with(AddressFamily::INET, SocketType::DGRAM, flags, None)?;
        set_socket_reuseaddr(&socket, true)?;
        set_socket_reuseport(&socket, true)?;
        bind(
            &socket,
            &SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, Self::group().port()),
        )?;
        Ok(socket.into())
    }

    /// Hears the app from now on, once its network is there. What it asks
    /// waits for [`Self::answer`].
    pub fn join(self) -> Option<Self> {
        let joined = set_ip_add_membership(&self.0, Self::group().ip(), &Ipv4Addr::UNSPECIFIED);
        // The answers to the group stay in the app's network.
        let joined = joined.and_then(|()| set_ip_multicast_ttl(&self.0, 0));
        match joined {
            Ok(()) => Some(self),
            Err(error) => {
                tracing::debug!(%error, "no local network to find devices on");
                None
            }
        }
    }

    /// Answers for as long as the launcher runs.
    pub fn answer(self) {
        thread::spawn(move || {
            if let Err(error) = self.serve() {
                tracing::warn!(%error, "the app finds no devices on the network");
            }
        });
    }

    fn serve(self) -> Result<()> {
        let socket = Arc::new(self.0);
        let resolved = Arc::new(Resolved::default());
        let mut packet = vec![0; 9000];
        loop {
            let (length, from) = socket.recv_from(&mut packet)?;
            for asked in Asked::read(&packet[..length]) {
                // Each question at work holds one.
                if Arc::strong_count(&resolved) > Self::most() {
                    break;
                }
                let (socket, resolved) = (Arc::clone(&socket), Arc::clone(&resolved));
                thread::spawn(move || Self::reply(&socket, from, &asked, &*resolved));
            }
        }
    }

    fn reply(socket: &UdpSocket, from: SocketAddr, asked: &Asked, lookup: &impl Lookup) {
        // Who asks from another port knows no mDNS, and hears no group.
        let simple = from.port() != Self::group().port();
        let to = if simple { from } else { Self::group().into() };
        let send = |answers: &[Vec<u8>]| {
            for answer in answers {
                if let Err(error) = socket.send_to(answer, to) {
                    tracing::debug!(%error, "an app was not answered");
                }
            }
        };
        let answers = Self::answers(asked, simple, lookup);
        send(&answers);
        if asked.kind() == Kind::Service {
            // resolved gives the services that answered first, and by then
            // knows the others.
            thread::sleep(Duration::from_secs(1));
            let mut more = Self::answers(asked, simple, lookup);
            more.retain(|answer| !answers.contains(answer));
            send(&more);
        }
    }

    /// The packets that answer it. Each service is in one of its own, with
    /// where it is, as its computer would send it.
    fn answers(asked: &Asked, simple: bool, lookup: &impl Lookup) -> Vec<Vec<u8>> {
        let found = lookup.records(asked.name(), asked.kind());
        if asked.kind() != Kind::Service {
            let packet = (!found.is_empty()).then(|| asked.packet(simple, &found, &[]));
            return packet.into_iter().collect();
        }
        let service = |record: Record| {
            let place = record.place(lookup);
            asked.packet(simple, &[record], &place)
        };
        found.into_iter().map(service).collect()
    }
}

#[cfg(test)]
mod tests;
