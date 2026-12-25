//! Reading a provider's file, and refusing what sys-vpn will not take.

use std::net::Ipv4Addr;

use super::{
    value::{endpoint, ipv4_net, key},
    Peer, Tunnel,
};

#[derive(Clone, Copy)]
enum Section {
    Interface,
    Peer,
}

impl Section {
    /// The section that `line`, such as `[Peer]`, starts.
    fn parse(line: &str) -> Result<Self, String> {
        match line.to_ascii_lowercase().as_str() {
            "[interface]" => Ok(Self::Interface),
            "[peer]" => Ok(Self::Peer),
            _ => Err(format!("no such section {line}")),
        }
    }
}

/// What the lines read so far have set.
#[derive(Default)]
struct Draft {
    private_key: Option<String>,
    addresses: Vec<(Ipv4Addr, u8)>,
    dns: Vec<Ipv4Addr>,
    mtu: Option<u16>,
    /// How many `[Peer]` sections there are.
    peers: usize,
    public_key: Option<String>,
    preshared_key: Option<String>,
    endpoint: Option<(String, u16)>,
    keepalive: Option<u16>,
    /// Whether the peer takes all of IPv4.
    everything: bool,
}

impl Tunnel {
    /// Reads a provider's file.
    ///
    /// # Errors
    /// With the line that sys-vpn does not take, or with what the file lacks.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut draft = Draft::default();
        let mut section = None;
        for (number, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            draft
                .take_line(line, &mut section)
                .map_err(|e| format!("line {}: {e}", number + 1))?;
        }
        draft.finish()
    }
}

impl Draft {
    /// Takes one line: the start of a section, or a setting in `section`.
    fn take_line(&mut self, line: &str, section: &mut Option<Section>) -> Result<(), String> {
        if line.starts_with('[') {
            let started = Section::parse(line)?;
            if matches!(started, Section::Peer) {
                self.peers += 1;
            }
            *section = Some(started);
            return Ok(());
        }
        let (name, value) = line.split_once('=').ok_or("not `Name = value`")?;
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
        match section {
            Some(Section::Interface) => self.set_interface(&name, value),
            Some(Section::Peer) => self.set_peer(&name, value),
            None => Err("a setting outside a section".to_owned()),
        }
    }

    /// A setting of this end of the tunnel.
    fn set_interface(&mut self, name: &str, value: &str) -> Result<(), String> {
        match name {
            "privatekey" => self.private_key = Some(key("PrivateKey", value)?),
            "address" => {
                for v in list(value) {
                    self.addresses.extend(ipv4_net(v)?);
                }
            }
            // An IPv6 resolver is skipped like an IPv6 address; a search
            // domain is not something sys-vpn uses.
            "dns" => self
                .dns
                .extend(list(value).filter_map(|v| v.parse::<Ipv4Addr>().ok())),
            "mtu" => {
                let mtu = value.parse().ok().filter(|m| (1280..=9000).contains(m));
                self.mtu = Some(mtu.ok_or_else(|| format!("not an MTU: {value}"))?);
            }
            // The port this end listens on: any will do.
            "listenport" => {}
            "preup" | "postup" | "predown" | "postdown" | "saveconfig" | "table" | "fwmark" => {
                return Err(format!(
                    "{name} is not taken: sys-vpn runs no commands from the file and makes its own routes"
                ));
            }
            _ => return Err(format!("no such setting {name}")),
        }
        Ok(())
    }

    /// A setting of the provider's end.
    fn set_peer(&mut self, name: &str, value: &str) -> Result<(), String> {
        match name {
            "publickey" => self.public_key = Some(key("PublicKey", value)?),
            "presharedkey" => self.preshared_key = Some(key("PresharedKey", value)?),
            "endpoint" => self.endpoint = Some(endpoint(value)?),
            "allowedips" => self.everything |= list(value).any(|v| v == "0.0.0.0/0"),
            "persistentkeepalive" => {
                let seconds = value.parse();
                self.keepalive = Some(seconds.map_err(|_| format!("not a number: {value}"))?);
            }
            _ => return Err(format!("no such setting {name}")),
        }
        Ok(())
    }

    /// The tunnel, once every line is read, if nothing it needs is missing.
    fn finish(self) -> Result<Tunnel, String> {
        if self.peers != 1 {
            return Err(format!(
                "{} peers: sys-vpn takes a file with exactly one",
                self.peers
            ));
        }
        let (host, port) = self.endpoint.ok_or("the peer has no Endpoint")?;
        if !self.everything {
            return Err("the peer's AllowedIPs do not take 0.0.0.0/0, so not everything would go through it".to_owned());
        }
        if self.addresses.is_empty() {
            return Err("no IPv4 Address".to_owned());
        }
        Ok(Tunnel {
            private_key: self.private_key.ok_or("no PrivateKey")?,
            addresses: self.addresses,
            dns: self.dns,
            mtu: self.mtu,
            peer: Peer {
                public_key: self.public_key.ok_or("the peer has no PublicKey")?,
                preshared_key: self.preshared_key,
                host,
                port,
                keepalive: self.keepalive,
            },
        })
    }
}

/// The values of a setting that takes several, with commas between them.
fn list(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|v| !v.is_empty())
}
