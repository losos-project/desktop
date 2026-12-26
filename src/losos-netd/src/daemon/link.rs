//! One network card or link: what the daemon knows of it, what nmcli calls its
//! state, and leaving the network it is on.

use std::path::Path;
use std::process::Child;
use std::time::Instant;

use losos_netd::wpa::{AccessPoint, Control};

use super::dhcp::DHCP_DIR;
use super::programs::{ip, stop};
use super::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Ethernet,
    Wifi,
    /// A link to the host or the gateway, by its role in the configuration.
    Static,
}

pub(super) struct Link {
    pub(super) kind: Kind,
    /// Its own address, before schizo mode gave it a random one.
    pub(super) mac: String,
    pub(super) dhcp: Option<Child>,
    pub(super) wpa: Option<Child>,
    /// Ethernet: whether the cable is in. Wi-Fi: whether associated.
    pub(super) carrier: bool,
    /// The address DHCP gave it, and its servers.
    pub(super) ipv4: Option<String>,
    /// Wi-Fi: the saved network it is on or joining, and since when.
    pub(super) wifi: Option<(String, Instant, bool)>,
    /// Wi-Fi: when the joined network went, while `wpa_supplicant` looks for
    /// it again.
    pub(super) lost: Option<Instant>,
    /// Wi-Fi: the last scan's access points.
    pub(super) scan: Vec<AccessPoint>,
    pub(super) last_scan: Option<Instant>,
    /// Set by `nmcli device disconnect`: no joining by itself until a
    /// `connect` or an `up`.
    pub(super) held: bool,
    /// Whether schizo mode's random MAC address is on it.
    pub(super) random_mac: bool,
}

impl Link {
    pub(super) fn new(kind: Kind, mac: String) -> Self {
        Self {
            kind,
            mac,
            dhcp: None,
            wpa: None,
            carrier: false,
            ipv4: None,
            wifi: None,
            lost: None,
            scan: Vec::new(),
            last_scan: None,
            held: false,
            random_mac: false,
        }
    }
}

impl State {
    pub(super) fn device_state(&self, link: &Link) -> &'static str {
        match link.kind {
            Kind::Ethernet if !link.carrier => "unavailable",
            Kind::Ethernet if link.ipv4.is_some() => "connected",
            Kind::Ethernet if link.held => "disconnected",
            Kind::Ethernet => "connecting (getting IP configuration)",
            Kind::Wifi if !self.radio || link.wpa.is_none() => "unavailable",
            Kind::Wifi => match &link.wifi {
                Some((_, _, true)) => "connected",
                Some(_) if link.carrier => "connecting (getting IP configuration)",
                Some(_) => "connecting (configuring)",
                None => "disconnected",
            },
            Kind::Static => "unmanaged",
        }
    }

    pub(super) fn general_state(&self) -> &'static str {
        let cards = self.links.values().filter(|l| l.kind != Kind::Static);
        let mut connecting = false;
        for link in cards {
            match self.device_state(link) {
                "connected" => return "connected",
                s if s.starts_with("connecting") => connecting = true,
                _ => {}
            }
        }
        if connecting {
            "connecting"
        } else {
            "disconnected"
        }
    }

    pub(super) fn active_on(&self, uuid: &str) -> Option<&str> {
        self.links.iter().find_map(|(name, link)| {
            matches!(&link.wifi, Some((u, _, _)) if u == uuid).then_some(name.as_str())
        })
    }

    pub(super) fn first_wifi(&self, ifname: Option<&str>) -> Result<String, String> {
        self.links
            .iter()
            .find(|(name, link)| {
                link.kind == Kind::Wifi && ifname.is_none_or(|i| i == name.as_str())
            })
            .map(|(name, _)| name.clone())
            .ok_or_else(|| match ifname {
                Some(i) => format!("Device '{i}' not found."),
                None => "No Wi-Fi device found.".into(),
            })
    }
}

pub(super) fn disconnect(state: &mut State, device: &str) {
    if let Some(link) = state.links.get_mut(device) {
        if link.kind == Kind::Wifi {
            if let Ok(control) = Control::open(device) {
                let _ = control.ok("DISCONNECT");
                let _ = control.request("REMOVE_NETWORK all");
            }
            link.wifi = None;
        }
        stop(&mut link.dhcp);
        ip(&["-4", "addr", "flush", "dev", device]);
        let _ = std::fs::remove_file(Path::new(DHCP_DIR).join(device));
        link.carrier = link.kind == Kind::Ethernet && link.carrier;
    }
}
