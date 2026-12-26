//! A Wi-Fi card's look: scanning, its MAC address and its association. The
//! networks it joins and loses are `join`'s.

mod join;

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use losos_netd::saved::Saved;
use losos_netd::wpa::{self, Control};
use tracing::warn;

use super::dhcp::{spawn_dhcp, DHCP_DIR};
use super::link::Link;
use super::programs::{ip, stop};
use super::State;
pub(super) use join::join;
use join::Change;

/// How long a network that failed to join is left out of joining by
/// itself, so a wrong saved passphrase is not retried in a loop.
const FAILED_PAUSE: Duration = Duration::from_mins(2);
/// How often a Wi-Fi card that is not connected is asked to scan.
const SCAN_EVERY: Duration = Duration::from_secs(30);

impl State {
    pub(super) fn wifi(&mut self, name: &str) {
        let schizo = self.schizo_on();
        let now = Instant::now();
        self.failed
            .retain(|_, at| now.duration_since(*at) < FAILED_PAUSE);
        // The networks to join by itself, without those that just failed.
        let saved: Vec<Saved> = self
            .all_saved()
            .filter(|s| !self.failed.contains_key(&s.uuid))
            .cloned()
            .collect();
        let Some(link) = self.links.get_mut(name) else {
            return;
        };
        if !self.radio {
            link.radio_off(name);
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
            link.set_random_mac(&control, schizo);
        }
        if let Ok(results) = control.request("SCAN_RESULTS") {
            link.scan = wpa::parse_scan(&results);
        }
        let status = control.request("STATUS").unwrap_or_default();
        let completed = wpa::status_value(&status, "wpa_state") == Some("COMPLETED");
        let associated = (completed != link.carrier).then(|| link.set_associated(name, completed));
        let change = if link.wifi.is_some() {
            link.follow_join(&control, completed)
        } else if link.held {
            None
        } else {
            link.join_best(&control, &saved, schizo)
        };
        link.scan_when_due(&control);
        if let Some(Change::Failed(uuid)) = &change {
            self.failed.insert(uuid.clone(), Instant::now());
        }
        for event in associated.into_iter().chain(change.map(|c| c.text())) {
            self.changed(format!("{name}: {event}"));
        }
    }
}

impl Link {
    /// Stops everything on the card, while the radio is off.
    fn radio_off(&mut self, name: &str) {
        if self.wpa.is_some() {
            stop(&mut self.dhcp);
            stop(&mut self.wpa);
            ip(&["-4", "addr", "flush", "dev", name]);
            ip(&["link", "set", "dev", name, "down"]);
            self.wifi = None;
            self.scan.clear();
        }
    }

    /// Has `wpa_supplicant` use a random MAC address, or the card's own.
    fn set_random_mac(&mut self, control: &Control, random: bool) {
        let flag = if random { "1" } else { "0" };
        let _ = control.ok(&format!("SET preassoc_mac_addr {flag}"));
        let _ = control.ok(&format!("SET mac_addr {flag}"));
        self.random_mac = random;
        // The join in progress, if any, starts again with the address.
        if self.wifi.is_some() {
            let _ = control.ok("DISCONNECT");
            let _ = control.ok("RECONNECT");
        }
    }

    /// Asks for an address once the card is associated, and gives up the one
    /// it had once it is not. What it returns is for `nmcli monitor`.
    fn set_associated(&mut self, name: &str, associated: bool) -> String {
        self.carrier = associated;
        if associated {
            self.dhcp = spawn_dhcp(name);
            return "associated".to_owned();
        }
        stop(&mut self.dhcp);
        ip(&["-4", "addr", "flush", "dev", name]);
        let _ = std::fs::remove_file(Path::new(DHCP_DIR).join(name));
        "disassociated".to_owned()
    }

    /// Scans now and then while no network is joined.
    fn scan_when_due(&mut self, control: &Control) {
        let joined = matches!(self.wifi, Some((_, _, true)));
        if !joined && self.last_scan.is_none_or(|t| t.elapsed() > SCAN_EVERY) {
            let _ = control.request("SCAN");
            self.last_scan = Some(Instant::now());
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
