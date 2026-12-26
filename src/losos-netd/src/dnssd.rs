//! A DNS-SD browse in one mDNS query, for the edges on the networks this
//! machine joins (docs/network-machine.md, "Through an edge"). LosOS boxes
//! ask resolved for `_losos-edge._tcp`; this machine has no resolved, so it
//! asks the network itself: one question for the service's PTR, sent from a
//! port of its own so every responder answers it directly (RFC 6762, 6.7),
//! and every answer's records read into the adverts the path rule takes.
//!
//! Only the packets are here, and tested as such; the sockets are the
//! daemon's.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use losos_edge_path::Advert;

/// The service LosOS edges advertise.
pub const SERVICE: &str = "_losos-edge._tcp.local";

const PTR: u16 = 12;
const TXT: u16 = 16;
const SRV: u16 = 33;
const A: u16 = 1;
const AAAA: u16 = 28;

/// The question: PTR for [`SERVICE`], class IN with the unicast-response
/// bit, which a query from a port other than 5353 implies anyway.
#[must_use]
pub fn query() -> Vec<u8> {
    let mut packet = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    push_name(&mut packet, SERVICE);
    packet.extend_from_slice(&PTR.to_be_bytes());
    packet.extend_from_slice(&0x8001u16.to_be_bytes());
    packet
}

/// Writes `name` as a packet holds it: each label after its length, which is
/// 63 at most, then an empty one.
fn push_name(packet: &mut Vec<u8>, name: &str) {
    for label in name.split('.') {
        packet.push(u8::try_from(label.len()).unwrap_or(u8::MAX));
        packet.extend_from_slice(label.as_bytes());
    }
    packet.push(0);
}

/// What the answers said so far, across every packet of one browse.
#[derive(Debug, Default)]
pub struct Answers {
    instances: Vec<String>,
    srv: BTreeMap<String, (String, u16)>,
    txt: BTreeMap<String, Vec<String>>,
    hosts: BTreeMap<String, Vec<IpAddr>>,
}

impl Answers {
    /// Reads one response's records, from every section; anything that is
    /// not a well-formed response is ignored.
    pub fn read(&mut self, packet: &[u8]) {
        let _ = self.try_read(packet);
    }

    fn try_read(&mut self, packet: &[u8]) -> Option<()> {
        let header = packet.get(..12)?;
        // A response, not someone's question.
        if header[2] & 0x80 == 0 {
            return None;
        }
        let count = |at: usize| usize::from(u16::from_be_bytes([header[at], header[at + 1]]));
        let questions = count(4);
        let records = count(6) + count(8) + count(10);
        let mut at = 12;
        for _ in 0..questions {
            let (_, next) = name(packet, at)?;
            at = next + 4;
        }
        for _ in 0..records {
            let (owner, next) = name(packet, at)?;
            let fixed = packet.get(next..next + 10)?;
            let kind = u16::from_be_bytes([fixed[0], fixed[1]]);
            let length = usize::from(u16::from_be_bytes([fixed[8], fixed[9]]));
            let start = next + 10;
            let data = packet.get(start..start + length)?;
            let owner = owner.to_ascii_lowercase();
            match kind {
                PTR if owner == SERVICE => {
                    let (instance, _) = name(packet, start)?;
                    if !self.instances.contains(&instance) {
                        self.instances.push(instance);
                    }
                }
                SRV if data.len() > 6 => {
                    let port = u16::from_be_bytes([data[4], data[5]]);
                    let (target, _) = name(packet, start + 6)?;
                    self.srv.insert(owner, (target.to_ascii_lowercase(), port));
                }
                TXT => {
                    let mut strings = Vec::new();
                    let mut i = 0;
                    while let Some(&len) = data.get(i) {
                        let s = data.get(i + 1..i + 1 + usize::from(len))?;
                        strings.push(String::from_utf8_lossy(s).into_owned());
                        i += 1 + usize::from(len);
                    }
                    self.txt.insert(owner, strings);
                }
                A if length == 4 => {
                    let ip = IpAddr::V4(Ipv4Addr::new(data[0], data[1], data[2], data[3]));
                    self.hosts.entry(owner).or_default().push(ip);
                }
                AAAA if length == 16 => {
                    let bytes: [u8; 16] = data.try_into().ok()?;
                    self.hosts
                        .entry(owner)
                        .or_default()
                        .push(IpAddr::V6(Ipv6Addr::from(bytes)));
                }
                _ => {}
            }
            at = start + length;
        }
        Some(())
    }

    /// One advert per instance whose SRV and host address arrived, IPv4
    /// first, as lososd's browse hands them to the path rule.
    #[must_use]
    pub fn adverts(&self) -> Vec<Advert> {
        self.instances
            .iter()
            .filter_map(|instance| {
                let key = instance.to_ascii_lowercase();
                let (host, port) = self.srv.get(&key)?;
                let addresses = self.hosts.get(host)?;
                let address = addresses
                    .iter()
                    .find(|a| a.is_ipv4())
                    .or_else(|| addresses.first())?;
                let txt = self.txt.get(&key);
                let record = |k: &str| {
                    txt?.iter()
                        .find_map(|s| s.strip_prefix(k)?.strip_prefix('=').map(str::to_owned))
                };
                let name = instance
                    .strip_suffix(&format!(".{SERVICE}"))
                    .unwrap_or(instance)
                    .to_owned();
                Some(Advert {
                    name,
                    host: host.trim_end_matches('.').to_owned(),
                    address: address.to_string(),
                    port: *port,
                    url: record("url"),
                    tunnel: record("tunnel"),
                })
            })
            .collect()
    }
}

/// A name at `at`, following compression pointers, and where the record
/// goes on after it. Labels are joined with dots, without a final one.
fn name(packet: &[u8], mut at: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = Vec::new();
    let mut end = None;
    // A pointer only ever goes back, but a hostile packet could loop.
    for _ in 0..64 {
        let len = *packet.get(at)?;
        match len {
            0 => {
                return Some((labels.join("."), end.unwrap_or(at + 1)));
            }
            l if l & 0xc0 == 0xc0 => {
                let low = *packet.get(at + 1)?;
                end.get_or_insert(at + 2);
                at = usize::from(u16::from_be_bytes([l & 0x3f, low]));
            }
            l if l < 64 => {
                let label = packet.get(at + 1..at + 1 + usize::from(l))?;
                labels.push(String::from_utf8_lossy(label).into_owned());
                at += 1 + usize::from(l);
            }
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests;
