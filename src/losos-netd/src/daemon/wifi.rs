//! A Wi-Fi card's look: scanning, joining the strongest saved network in reach,
//! and noticing when a join fails or a network goes.

use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use losos_netd::saved::Saved;
use losos_netd::wpa::{self, Control};
use tracing::warn;

use super::dhcp::{spawn_dhcp, DHCP_DIR};
use super::programs::{ip, stop};
use super::State;

/// How long a Wi-Fi join gets before it counts as failed: association, the
/// handshake, DHCP. A wrong passphrase is a handshake that never ends.
const JOIN_TIME: Duration = Duration::from_secs(40);
/// How long a network that failed to join is left out of joining by
/// itself, so a wrong saved passphrase is not retried in a loop.
const FAILED_PAUSE: Duration = Duration::from_secs(120);
/// How often a Wi-Fi card that is not connected is asked to scan.
const SCAN_EVERY: Duration = Duration::from_secs(30);

impl State {
    pub(super) fn wifi(&mut self, name: &str) {
        let radio = self.radio;
        let schizo = self.schizo_on();
        let saved: Vec<Saved> = self.all_saved().cloned().collect();
        let now = Instant::now();
        self.failed
            .retain(|_, at| now.duration_since(*at) < FAILED_PAUSE);
        let failed: Vec<String> = self.failed.keys().cloned().collect();
        let Some(link) = self.links.get_mut(name) else {
            return;
        };
        if !radio {
            if link.wpa.is_some() {
                stop(&mut link.dhcp);
                stop(&mut link.wpa);
                ip(&["-4", "addr", "flush", "dev", name]);
                ip(&["link", "set", "dev", name, "down"]);
                link.wifi = None;
                link.scan.clear();
            }
            return;
        }
        if link.wpa.is_none() {
            ip(&["link", "set", "dev", name, "up"]);
            link.wpa = spawn_wpa(name);
            return;
        }
        let Ok(control) = Control::open(name) else {
            return;
        };
        if link.random_mac != schizo {
            let flag = if schizo { "1" } else { "0" };
            let _ = control.ok(&format!("SET preassoc_mac_addr {flag}"));
            let _ = control.ok(&format!("SET mac_addr {flag}"));
            link.random_mac = schizo;
            // The join in progress, if any, starts again with the address.
            if link.wifi.is_some() {
                let _ = control.ok("DISCONNECT");
                let _ = control.ok("RECONNECT");
            }
        }
        if let Ok(results) = control.request("SCAN_RESULTS") {
            link.scan = wpa::parse_scan(&results);
        }
        let status = control.request("STATUS").unwrap_or_default();
        let completed = wpa::status_value(&status, "wpa_state") == Some("COMPLETED");
        let mut events = Vec::new();
        if completed != link.carrier {
            link.carrier = completed;
            if completed {
                link.dhcp = spawn_dhcp(name);
            } else {
                stop(&mut link.dhcp);
                ip(&["-4", "addr", "flush", "dev", name]);
                let _ = std::fs::remove_file(Path::new(DHCP_DIR).join(name));
            }
            events.push(format!(
                "{name}: {}",
                if completed {
                    "associated"
                } else {
                    "disassociated"
                }
            ));
        }
        match &mut link.wifi {
            Some((uuid, since, joined)) => {
                if completed && link.ipv4.is_some() {
                    link.lost = None;
                    if !*joined {
                        *joined = true;
                        events.push(format!("{name}: joined"));
                    }
                } else if !*joined && since.elapsed() > JOIN_TIME {
                    let uuid = uuid.clone();
                    let _ = control.ok("DISCONNECT");
                    let _ = control.request("REMOVE_NETWORK all");
                    link.wifi = None;
                    self.failed.insert(uuid, Instant::now());
                    events.push(format!("{name}: could not join"));
                } else if *joined && !completed {
                    // Lost: wpa_supplicant looks for it again by itself, and
                    // if it has not found it in a join's time, the next look
                    // picks the best network there is. Not a failure, so it
                    // is not left out.
                    if link.lost.get_or_insert_with(Instant::now).elapsed() > JOIN_TIME {
                        let _ = control.request("REMOVE_NETWORK all");
                        link.wifi = None;
                        link.lost = None;
                        events.push(format!("{name}: lost the network"));
                    }
                }
            }
            None if !link.held => {
                // Joins the strongest saved network in reach by itself.
                let best = link
                    .scan
                    .iter()
                    .filter_map(|ap| {
                        let s = saved
                            .iter()
                            .find(|s| s.ssid == ap.ssid && !failed.contains(&s.uuid))?;
                        Some((ap.signal, s.clone()))
                    })
                    .max_by_key(|(signal, _)| *signal);
                if let Some((_, network)) = best {
                    if join(&control, &network, schizo).is_ok() {
                        link.wifi = Some((network.uuid.clone(), Instant::now(), false));
                        events.push(format!("{name}: joining {}", network.name));
                    }
                }
            }
            None => {}
        }
        if link.wifi.as_ref().is_none_or(|(_, _, joined)| !*joined)
            && link.last_scan.is_none_or(|t| t.elapsed() > SCAN_EVERY)
        {
            let _ = control.request("SCAN");
            link.last_scan = Some(Instant::now());
        }
        for event in events {
            self.changed(event);
        }
    }
}

fn spawn_wpa(name: &str) -> Option<Child> {
    Command::new("wpa_supplicant")
        .args([
            "-i",
            name,
            "-D",
            "nl80211,wext",
            "-c",
            "/run/losos-netd/wpa_supplicant.conf",
        ])
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| warn!(name, error = %e, "cannot start wpa_supplicant"))
        .ok()
}

/// Has wpa_supplicant join `network`, and nothing else.
pub(super) fn join(control: &Control, network: &Saved, schizo: bool) -> io::Result<()> {
    let _ = control.request("REMOVE_NETWORK all");
    let id = control.request("ADD_NETWORK")?.trim().to_owned();
    if id.parse::<u32>().is_err() {
        return Err(io::Error::other(format!("wpa_supplicant: {id}")));
    }
    for (key, value) in network.wpa_settings() {
        control.ok(&format!("SET_NETWORK {id} {key} {value}"))?;
    }
    if schizo {
        control.ok(&format!("SET_NETWORK {id} mac_addr 1"))?;
    }
    control.ok(&format!("SELECT_NETWORK {id}"))
}
