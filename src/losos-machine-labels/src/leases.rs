//! The addresses libvirt's DHCP gave the machines on its default network.

use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::time::{SystemTime, UNIX_EPOCH};

use miette::IntoDiagnostic;

/// libvirt's own record of the leases on its default network's bridge. It
/// runs dnsmasq without a lease file, so there is no `default.leases`.
pub const FILE: &str = "/var/lib/libvirt/dnsmasq/virbr0.status";

/// The leases still running, as pairs of a MAC and its IPv4 address.
#[derive(Debug, Default)]
pub struct Leases(pub Vec<(String, Ipv4Addr)>);

impl Leases {
    /// The record as it is on the disk, empty before the first lease.
    pub fn snapshot() -> miette::Result<Vec<u8>> {
        match std::fs::read(FILE) {
            Ok(record) => Ok(record),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error).into_diagnostic(),
        }
    }

    /// The leases a snapshot of the record names at this moment.
    pub fn read(record: &[u8]) -> miette::Result<Self> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs());
        Self::at(record, now)
    }

    /// The leases running at `now`. One that never expires has expiry 0.
    fn at(record: &[u8], now: u64) -> miette::Result<Self> {
        if record.trim_ascii().is_empty() {
            return Ok(Self::default());
        }
        let entries: Vec<serde_json::Value> = serde_json::from_slice(record).into_diagnostic()?;
        Ok(Self(
            entries
                .iter()
                .filter_map(|entry| {
                    let expires = entry["expiry-time"].as_u64()?;
                    let mac = entry["mac-address"].as_str()?.to_ascii_lowercase();
                    let address = entry["ip-address"].as_str()?.parse().ok()?;
                    (crate::domain::is_mac(&mac) && (expires == 0 || expires > now))
                        .then_some((mac, address))
                })
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Leases;

    #[test]
    fn reads_the_leases_that_still_run() {
        let record = br#"[
          {"ip-address": "192.168.122.11", "mac-address": "52:54:00:00:00:0A", "expiry-time": 100},
          {"ip-address": "192.168.122.12", "mac-address": "52:54:00:00:00:02", "expiry-time": 10},
          {"ip-address": "192.168.122.13", "mac-address": "52:54:00:00:00:03", "expiry-time": 0},
          {"ip-address": "fd00::14", "mac-address": "52:54:00:00:00:04", "expiry-time": 100},
          {"ip-address": "192.168.122.15", "mac-address": "x } add element", "expiry-time": 100}
        ]"#;
        let leases = Leases::at(record, 50).expect("the record is read");
        assert_eq!(
            leases.0,
            [
                (
                    "52:54:00:00:00:0a".to_string(),
                    [192, 168, 122, 11].into()
                ),
                (
                    "52:54:00:00:00:03".to_string(),
                    [192, 168, 122, 13].into()
                ),
            ]
        );
    }

    #[test]
    fn an_empty_record_has_no_leases() {
        assert!(Leases::at(b"\n", 0).expect("nothing to read").0.is_empty());
        assert!(Leases::at(b"not libvirt's", 0).is_err());
    }
}
