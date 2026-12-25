//! Reading a provider's file, and refusing what sys-vpn will not take.

use std::net::Ipv4Addr;

use super::{
    value::{endpoint, ipv4_net, key},
    Peer, Tunnel,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Interface,
    Peer,
}

impl Tunnel {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut section = Section::None;
        let mut peers = 0;
        let mut private_key = None;
        let mut addresses = Vec::new();
        let mut dns = Vec::new();
        let mut mtu = None;
        let (mut public_key, mut preshared_key, mut end, mut keepalive) = (None, None, None, None);
        let mut everything = false;

        for (number, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let at = |e: String| format!("line {}: {e}", number + 1);
            if line.starts_with('[') {
                section = match line.to_ascii_lowercase().as_str() {
                    "[interface]" => Section::Interface,
                    "[peer]" => {
                        peers += 1;
                        Section::Peer
                    }
                    _ => return Err(at(format!("no such section {line}"))),
                };
                continue;
            }
            let (name, value) = line
                .split_once('=')
                .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim()))
                .ok_or_else(|| at("not `Name = value`".to_owned()))?;
            let list = || value.split(',').map(str::trim).filter(|v| !v.is_empty());
            match (section, name.as_str()) {
                (Section::Interface, "privatekey") => {
                    private_key = Some(key("PrivateKey", value).map_err(at)?);
                }
                (Section::Interface, "address") => {
                    for v in list() {
                        if let Some(net) = ipv4_net(v).map_err(at)? {
                            addresses.push(net);
                        }
                    }
                }
                (Section::Interface, "dns") => {
                    for v in list() {
                        // An IPv6 resolver is skipped like an IPv6 address;
                        // a search domain is not something sys-vpn uses.
                        if let Ok(ip) = v.parse::<Ipv4Addr>() {
                            dns.push(ip);
                        }
                    }
                }
                (Section::Interface, "mtu") => {
                    mtu = Some(
                        value
                            .parse::<u16>()
                            .ok()
                            .filter(|m| (1280..=9000).contains(m))
                            .ok_or_else(|| at(format!("not an MTU: {value}")))?,
                    );
                }
                // The port this end listens on: any will do.
                (Section::Interface, "listenport") => {}
                (
                    Section::Interface,
                    n @ ("preup" | "postup" | "predown" | "postdown" | "saveconfig" | "table"
                    | "fwmark"),
                ) => {
                    return Err(at(format!(
                        "{n} is not taken: sys-vpn runs no commands from the file and makes its own routes"
                    )));
                }
                (Section::Peer, "publickey") => {
                    public_key = Some(key("PublicKey", value).map_err(at)?);
                }
                (Section::Peer, "presharedkey") => {
                    preshared_key = Some(key("PresharedKey", value).map_err(at)?);
                }
                (Section::Peer, "endpoint") => end = Some(endpoint(value).map_err(at)?),
                (Section::Peer, "allowedips") => {
                    everything |= list().any(|v| v == "0.0.0.0/0");
                }
                (Section::Peer, "persistentkeepalive") => {
                    keepalive = Some(
                        value
                            .parse::<u16>()
                            .map_err(|_| at(format!("not a number: {value}")))?,
                    );
                }
                (Section::None, _) => return Err(at("a setting outside a section".to_owned())),
                (_, n) => return Err(at(format!("no such setting {n}"))),
            }
        }

        if peers != 1 {
            return Err(format!(
                "{peers} peers: sys-vpn takes a file with exactly one"
            ));
        }
        let (host, port) = end.ok_or("the peer has no Endpoint")?;
        if !everything {
            return Err("the peer's AllowedIPs do not take 0.0.0.0/0, so not everything would go through it".to_owned());
        }
        if addresses.is_empty() {
            return Err("no IPv4 Address".to_owned());
        }
        Ok(Tunnel {
            private_key: private_key.ok_or("no PrivateKey")?,
            addresses,
            dns,
            mtu,
            peer: Peer {
                public_key: public_key.ok_or("the peer has no PublicKey")?,
                preshared_key,
                host,
                port,
                keepalive,
            },
        })
    }
}
