//! The addresses DHCP gave the machines on their network, from the lease
//! file of the dnsmasq that runs it (nixos/modules/machine-dns.nix).

use std::{
    fs,
    io::{self, ErrorKind},
    net::Ipv4Addr,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

/// The lease file.
#[derive(Clone, Copy, Debug)]
pub struct LeaseFile<'a>(&'a Path);

impl Default for LeaseFile<'_> {
    fn default() -> Self {
        LeaseFile(Path::new("/var/lib/losos-machine-network/leases"))
    }
}

impl LeaseFile<'_> {
    /// What is in it now, empty before the first lease.
    ///
    /// # Errors
    /// It is there and not readable.
    pub fn snapshot(self) -> io::Result<Vec<u8>> {
        match fs::read(self.0) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            record => record,
        }
    }

    /// The leases in it that run now.
    ///
    /// # Errors
    /// It is there and not readable.
    pub fn leases(self) -> io::Result<Leases> {
        Ok(Leases::read(&self.snapshot()?))
    }
}

/// The leases that run, as pairs of a MAC in lower case and its address.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Leases(Vec<(String, Ipv4Addr)>);

impl Leases {
    /// The leases a snapshot of the file names that run at this moment.
    #[must_use]
    pub fn read(record: &[u8]) -> Leases {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs());
        Leases::at(record, now)
    }

    /// The leases running at `now`. One that never expires has expiry 0.
    ///
    /// dnsmasq rewrites the file in place, so a snapshot can end in the middle
    /// of a line, and an address cut short is another address: only a line
    /// with its end counts.
    #[must_use]
    pub fn at(record: &[u8], now: u64) -> Leases {
        let lease = |line: &[u8]| {
            let line = str::from_utf8(line.strip_suffix(b"\n")?).ok()?;
            let mut words = line.split(' ');
            let expires: u64 = words.next()?.parse().ok()?;
            let mac = words.next()?.to_ascii_lowercase();
            let address = words.next()?.parse().ok()?;
            (Leases::is_mac(&mac) && (expires == 0 || expires > now)).then_some((mac, address))
        };
        Leases(
            record
                .split_inclusive(|byte| *byte == b'\n')
                .filter_map(lease)
                .collect(),
        )
    }

    /// All of them.
    #[must_use]
    pub fn pairs(&self) -> &[(String, Ipv4Addr)] {
        &self.0
    }

    /// The addresses of the machine whose definition this is, by the MACs of
    /// its network cards. One that does not parse has none.
    #[must_use]
    pub fn of(&self, definition: &str) -> Vec<Ipv4Addr> {
        let Ok(document) = roxmltree::Document::parse(definition) else {
            return Vec::new();
        };
        let macs: Vec<String> = document
            .descendants()
            .filter(|node| node.has_tag_name("interface"))
            .filter_map(|card| card.children().find(|child| child.has_tag_name("mac")))
            .filter_map(|mac| mac.attribute("address"))
            .map(str::to_ascii_lowercase)
            .collect();
        self.0
            .iter()
            .filter(|(mac, _)| macs.contains(mac))
            .map(|(_, address)| *address)
            .collect()
    }

    /// Whether `address` is a MAC address, so it can go into an nft script.
    #[must_use]
    pub fn is_mac(address: &str) -> bool {
        let parts: Vec<_> = address.split(':').collect();
        parts.len() == 6
            && parts
                .iter()
                .all(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_hexdigit()))
    }
}

#[cfg(test)]
mod tests;
