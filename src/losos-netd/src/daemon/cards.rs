//! Finding the cards and links as they come and go, and the cards with a cable.

use std::io::Read;
use std::path::Path;

use super::dhcp::{spawn_dhcp, DHCP_DIR};
use super::files::read;
use super::link::{Kind, Link};
use super::programs::{ip, stop};
use super::State;

impl State {
    /// Finds the cards and links, names the links by MAC, and brings each
    /// up once.
    pub(super) fn discover(&mut self) {
        let Ok(entries) = std::fs::read_dir("/sys/class/net") else {
            return;
        };
        let mut present = Vec::new();
        for entry in entries.flatten() {
            let mut name = entry.file_name().to_string_lossy().into_owned();
            if name == "lo" {
                continue;
            }
            let sys = entry.path();
            let Some(mac) = read(sys.join("address")).map(|m| m.to_lowercase()) else {
                continue;
            };
            if let Some(link) = self.config.links.iter().find(|l| l.mac == mac).cloned() {
                if name != link.name {
                    ip(&["link", "set", "dev", &name, "down"]);
                    if !ip(&["link", "set", "dev", &name, "name", &link.name]) {
                        continue;
                    }
                    name.clone_from(&link.name);
                }
                present.push(name.clone());
                if !self.links.contains_key(&name) {
                    ip(&["link", "set", "dev", &name, "up"]);
                    ip(&["-4", "addr", "replace", &link.address, "dev", &name]);
                    if let Some(router) = &link.router {
                        ip(&[
                            "-4", "route", "replace", "default", "via", router, "dev", &name,
                            "metric", "900",
                        ]);
                    }
                    self.links
                        .insert(name.clone(), Link::new(Kind::Static, mac));
                    self.changed(format!("{name}: the link to the {}", link.role));
                }
                continue;
            }
            // Only devices, not anything virtual a program made here.
            if !sys.join("device").exists() {
                continue;
            }
            present.push(name.clone());
            if self.links.contains_key(&name) {
                continue;
            }
            let kind = if sys.join("wireless").exists() || sys.join("phy80211").exists() {
                Kind::Wifi
            } else {
                Kind::Ethernet
            };
            ip(&["link", "set", "dev", &name, "up"]);
            self.links.insert(name.clone(), Link::new(kind, mac));
            let what = if kind == Kind::Wifi {
                "Wi-Fi"
            } else {
                "Ethernet"
            };
            self.changed(format!("{name}: {what} card found"));
        }
        let gone: Vec<String> = self
            .links
            .keys()
            .filter(|n| !present.contains(n))
            .cloned()
            .collect();
        for name in gone {
            if let Some(mut link) = self.links.remove(&name) {
                stop(&mut link.dhcp);
                stop(&mut link.wpa);
            }
            let _ = std::fs::remove_file(Path::new(DHCP_DIR).join(&name));
            self.changed(format!("{name}: gone"));
        }
    }

    pub(super) fn ethernet(&mut self, name: &str) {
        let schizo = self.schizo_on();
        let Some(link) = self.links.get_mut(name) else {
            return;
        };
        if link.random_mac != schizo {
            stop(&mut link.dhcp);
            ip(&["link", "set", "dev", name, "down"]);
            let mac = if schizo {
                random_mac()
            } else {
                link.mac.clone()
            };
            ip(&["link", "set", "dev", name, "address", &mac]);
            ip(&["link", "set", "dev", name, "up"]);
            link.random_mac = schizo;
        }
        let carrier = read(format!("/sys/class/net/{name}/carrier")).as_deref() == Some("1");
        let want = carrier && !link.held;
        if want && link.dhcp.is_none() {
            link.dhcp = spawn_dhcp(name);
        } else if !want && link.dhcp.is_some() {
            stop(&mut link.dhcp);
            ip(&["-4", "addr", "flush", "dev", name]);
            let _ = std::fs::remove_file(Path::new(DHCP_DIR).join(name));
        }
        if carrier != link.carrier {
            link.carrier = carrier;
            let what = format!("{name}: {}", if carrier { "cable in" } else { "no cable" });
            self.changed(what);
        }
    }
}

/// A random, locally administered unicast MAC address.
fn random_mac() -> String {
    let mut bytes = [0u8; 6];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    }
    bytes[0] = (bytes[0] & 0xfc) | 0x02;
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":")
}
