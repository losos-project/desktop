//! A system's own network. Its programs use this computer's sockets, so
//! without one they would reach every service on 127.0.0.1 here.

use std::{
    fs::{self, File},
    io,
    net::Ipv4Addr,
    path::Path,
    process::Command,
};

use rustix::fs::{FlockOperation, fcntl_lock};

use crate::tool::Tool;

/// The network a system runs in, made by pasta. It reaches the internet, and
/// nothing on this computer but its DNS.
pub struct Network;

impl Network {
    const ADDRESS: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 15);
    const MASK: Ipv4Addr = Ipv4Addr::new(255, 255, 255, 0);
    const GATEWAY: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 2);
    const DNS: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 3);

    /// Where apps such as `SideStore` look for the device they run on, to
    /// install apps and turn on its developer services themselves.
    const DEVICE: &'static str = "10.7.0.1/32";

    /// What the system is told of the connection: the default route, Wi-Fi,
    /// and that both this and its cost, which is none, are known.
    const KIND: u32 = 1 | 2 | 4 | 32;

    /// `program` in the network.
    pub fn around(program: &Path) -> Command {
        let mut pasta = Command::new("pasta");
        pasta
            .args(["--quiet", "--config-net", "--ipv4-only"])
            .args(["--address", &Self::ADDRESS.to_string()])
            .args(["--netmask", &Self::MASK.to_string()])
            .args(["--gateway", &Self::GATEWAY.to_string()])
            .args(["--map-host-loopback", "none"])
            .args(["--dns-forward", &Self::DNS.to_string()])
            .args(["--dns-host", "127.0.0.53"])
            .args(["--tcp-ports", "none", "--udp-ports", "none"])
            .args(["--tcp-ns", "none", "--udp-ns", "none", "--"])
            .arg(program);
        pasta
    }

    /// Finishes the network from inside, and describes it in `folder` to the
    /// system, which believes the description while the file returned is open.
    pub fn describe(folder: &Path) -> Result<File, String> {
        Tool::new("ip", ["address", "add", Self::DEVICE, "dev", "lo"]).run()?;
        Self::write(folder).map_err(|error| format!("its network: {error}"))
    }

    fn write(folder: &Path) -> io::Result<File> {
        fs::write(folder.join("network-v4"), Self::record())?;
        fs::write(folder.join("network-dns"), format!("{}\n", Self::DNS))?;
        let lock = File::create(folder.join("network-dns.lock"))?;
        fcntl_lock(&lock, FlockOperation::NonBlockingLockExclusive)?;
        Ok(lock)
    }

    /// The one address, as iDroid's `NetworkLink` writes it.
    fn record() -> Vec<u8> {
        [Self::ADDRESS, Self::MASK, Self::GATEWAY]
            .iter()
            .flat_map(Ipv4Addr::octets)
            .chain(Self::KIND.to_be_bytes())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_its_one_address() {
        let record = Network::record();
        assert_eq!(record[..4], [10, 0, 2, 15]);
        assert_eq!(record[12..], [0, 0, 0, 39]);
    }
}
