//! One service, where it is.

use std::net::IpAddr;

/// What Avahi says of a service: card, protocol, name, kind, domain,
/// computer, the address's protocol, the address, port, text and flags.
pub type Answer = (
    i32,
    i32,
    String,
    String,
    String,
    String,
    i32,
    String,
    u16,
    Vec<Vec<u8>>,
    u32,
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    computer: String,
    card: i32,
    address: IpAddr,
    port: u16,
    /// What it says of itself, a `key=value` each.
    text: Vec<Vec<u8>>,
}

impl Service {
    /// With the first address, IPv4 before IPv6, if there is one.
    pub fn new(
        computer: String,
        port: u16,
        addresses: &[(i32, i32, Vec<u8>)],
        text: Vec<Vec<u8>>,
    ) -> Option<Self> {
        let read = |(card, _, bytes): &(i32, i32, Vec<u8>)| {
            let short = <[u8; 4]>::try_from(bytes.as_slice()).map(IpAddr::from);
            let long = || <[u8; 16]>::try_from(bytes.as_slice()).map(IpAddr::from);
            Some((*card, short.or_else(|_| long()).ok()?))
        };
        let addresses = addresses.iter().filter_map(read);
        let (card, address) = addresses.min_by_key(|(_, address)| address.is_ipv6())?;
        Some(Self {
            computer,
            card,
            address,
            port,
            text,
        })
    }

    /// As Avahi writes it, for the one who asked for `name` of `kind`.
    pub fn answer(self, name: &str, kind: &str) -> Answer {
        let protocol = i32::from(self.address.is_ipv6());
        (
            self.card,
            protocol,
            name.to_owned(),
            kind.to_owned(),
            "local".to_owned(),
            self.computer,
            protocol,
            self.address.to_string(),
            self.port,
            self.text,
            Self::heard_over_multicast(),
        )
    }

    /// The flag every answer here has.
    pub const fn heard_over_multicast() -> u32 {
        4
    }
}
