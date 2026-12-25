//! What resolved's replies mean: the services its browser sees, and where
//! each one is.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde_json::{json, Value};

/// One service instance as resolved's browser reports it. A box on two links,
/// or on one link over IPv4 and IPv6, is several instances of one service.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instance {
    pub name: String,
    pub service_type: String,
    pub domain: String,
    pub ifindex: i64,
    pub family: i64,
}

/// A browser's news about one instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    Added(Instance),
    Removed(Instance),
}

/// The instances one `BrowseServices` reply adds and removes. Entries without
/// a name, which resolved allows for a plain SRV service, cannot be resolved
/// by name and are skipped.
pub fn browse_events(parameters: &Value) -> impl Iterator<Item = Seen> + '_ {
    parameters
        .get("browserServiceData")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let instance = Instance {
                name: item.get("name")?.as_str()?.to_owned(),
                service_type: item.get("type")?.as_str()?.to_owned(),
                domain: item.get("domain")?.as_str()?.to_owned(),
                ifindex: item.get("ifindex")?.as_i64()?,
                family: item.get("family")?.as_i64()?,
            };
            match item.get("updateFlag")?.as_str()? {
                "added" => Some(Seen::Added(instance)),
                "removed" => Some(Seen::Removed(instance)),
                _ => None,
            }
        })
}

/// The parameters of a `ResolveService` call for one instance.
#[must_use]
pub fn resolve_parameters(instance: &Instance) -> Value {
    json!({
        "name": instance.name,
        "type": instance.service_type,
        "domain": instance.domain,
        "ifindex": instance.ifindex,
    })
}

/// What `ResolveService` says about an instance: the host and port of its
/// SRV record, the host's addresses, and its TXT strings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The host name without its final dot, `mattbox.local`.
    pub host: String,
    pub port: u16,
    /// Each address with the interface it was found on, which an IPv6
    /// link-local address needs as its scope.
    pub addresses: Vec<(IpAddr, u32)>,
    pub txt: Vec<String>,
}

/// Reads a `ResolveService` reply. The first SRV record wins: a box
/// publishes one.
pub fn parse_resolved(parameters: &Value) -> Option<Resolved> {
    let service = parameters.get("services")?.as_array()?.first()?;
    let host = service
        .get("hostname")?
        .as_str()?
        .trim_end_matches('.')
        .to_owned();
    let port = u16::try_from(service.get("port")?.as_u64()?).ok()?;
    let addresses = service
        .get("addresses")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let ifindex = a
                .get("ifindex")
                .and_then(Value::as_u64)
                .and_then(|i| u32::try_from(i).ok())
                .unwrap_or(0);
            let octets: Vec<u8> = a
                .get("address")?
                .as_array()?
                .iter()
                .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
                .collect::<Option<_>>()?;
            let ip = match octets.len() {
                4 => IpAddr::V4(Ipv4Addr::from(<[u8; 4]>::try_from(octets).ok()?)),
                16 => IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(octets).ok()?)),
                _ => return None,
            };
            Some((ip, ifindex))
        })
        .collect();
    let txt = parameters
        .get("txt")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect();
    Some(Resolved {
        host,
        port,
        addresses,
        txt,
    })
}

/// A TXT record's value for `key`, from its `key=value` strings.
#[must_use]
pub fn txt_value<'a>(txt: &'a [String], key: &str) -> Option<&'a str> {
    txt.iter()
        .filter_map(|t| t.split_once('='))
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

/// The addresses in a `ResolveHostname` reply, IPv4 first.
pub fn hostname_addresses(parameters: &Value) -> Vec<IpAddr> {
    let mut addresses: Vec<IpAddr> = parameters
        .get("addresses")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let octets: Vec<u8> = a
                .get("address")?
                .as_array()?
                .iter()
                .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
                .collect::<Option<_>>()?;
            match octets.len() {
                4 => Some(IpAddr::V4(Ipv4Addr::from(
                    <[u8; 4]>::try_from(octets).ok()?,
                ))),
                16 => Some(IpAddr::V6(Ipv6Addr::from(
                    <[u8; 16]>::try_from(octets).ok()?,
                ))),
                _ => None,
            }
        })
        .collect();
    addresses.sort_by_key(IpAddr::is_ipv6);
    addresses
}
