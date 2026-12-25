//! The way to a box by its own name, on a system without a LosOS boxes
//! machine in between.

use std::{
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    time::Duration,
};

use crate::boxes::{Missing, Route};

/// How long each of a box's addresses has to answer.
const ANSWER_WAIT: Duration = Duration::from_secs(3);

impl Route {
    /// The way straight to the box called `name`, through resolved's mDNS.
    ///
    /// # Errors
    /// When the name does not resolve or has no address.
    pub fn direct(name: String) -> Result<Self, Missing> {
        let found = (name.as_str(), 443)
            .to_socket_addrs()
            .map_err(|e| Missing::NotFound(format!("{name}: {e}")))?
            .collect::<Vec<_>>();
        match Self::answering(&found) {
            Some(address) => Ok(Self {
                name,
                address: address.ip(),
                machine: None,
            }),
            None => Err(Missing::NotFound(format!("{name} has no address"))),
        }
    }

    /// The first address that answers, or the first of all when none does.
    /// A box announces its IPv6 addresses too, and answers over IPv4 only.
    fn answering(found: &[SocketAddr]) -> Option<SocketAddr> {
        found
            .iter()
            .map(|a| SocketAddr::new(a.ip(), a.port()))
            .find(|a| TcpStream::connect_timeout(a, ANSWER_WAIT).is_ok())
            .or(found.first().copied())
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, TcpListener};

    use super::*;

    #[test]
    fn takes_the_address_that_answers() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        let open = listener.local_addr().expect("its address");
        let closed = SocketAddr::new(Ipv4Addr::new(127, 0, 0, 2).into(), open.port());
        assert_eq!(Route::answering(&[closed, open]), Some(open));
        assert_eq!(Route::answering(&[closed]), Some(closed));
        assert_eq!(Route::answering(&[]), None);
    }
}
