//! Joining a Wi-Fi network: the strongest saved one in reach, and noticing
//! when a join fails or a network goes.

use std::io;
use std::time::{Duration, Instant};

use losos_netd::saved::Saved;
use losos_netd::wpa::Control;

use crate::daemon::link::Link;

/// How long a Wi-Fi join gets before it counts as failed: association, the
/// handshake, DHCP. A wrong passphrase is a handshake that never ends.
const JOIN_TIME: Duration = Duration::from_secs(40);

/// What changed about the network a card is on or joining.
pub(super) enum Change {
    /// It is joining the network of this name.
    Joining(String),
    Joined,
    /// It could not join the network with this uuid.
    Failed(String),
    Lost,
}

impl Change {
    /// The words for `nmcli monitor`.
    pub(super) fn text(&self) -> String {
        match self {
            Self::Joining(network) => format!("joining {network}"),
            Self::Joined => "joined".to_owned(),
            Self::Failed(_) => "could not join".to_owned(),
            Self::Lost => "lost the network".to_owned(),
        }
    }
}

impl Link {
    /// Follows the network the card is on or joining. `completed` is whether
    /// `wpa_supplicant` is associated with it.
    pub(super) fn follow_join(&mut self, control: &Control, completed: bool) -> Option<Change> {
        let (uuid, since, joined) = self.wifi.as_mut()?;
        if completed && self.ipv4.is_some() {
            self.lost = None;
            let was_joined = std::mem::replace(joined, true);
            return (!was_joined).then_some(Change::Joined);
        }
        if !*joined && since.elapsed() > JOIN_TIME {
            let failed = Change::Failed(uuid.clone());
            let _ = control.ok("DISCONNECT");
            let _ = control.request("REMOVE_NETWORK all");
            self.wifi = None;
            return Some(failed);
        }
        // Lost: wpa_supplicant looks for it again by itself, and if it has
        // not found it in a join's time, the next look picks the best network
        // there is. Not a failure, so it is not left out.
        if *joined && !completed && self.lost.get_or_insert_with(Instant::now).elapsed() > JOIN_TIME
        {
            let _ = control.request("REMOVE_NETWORK all");
            self.wifi = None;
            self.lost = None;
            return Some(Change::Lost);
        }
        None
    }

    /// Joins the strongest network in reach out of `saved`.
    pub(super) fn join_best(
        &mut self,
        control: &Control,
        saved: &[Saved],
        schizo: bool,
    ) -> Option<Change> {
        let (_, network) = self
            .scan
            .iter()
            .filter_map(|ap| Some((ap.signal, saved.iter().find(|s| s.ssid == ap.ssid)?)))
            .max_by_key(|(signal, _)| *signal)?;
        join(control, network, schizo).ok()?;
        self.wifi = Some((network.uuid.clone(), Instant::now(), false));
        Some(Change::Joining(network.name.clone()))
    }
}

/// Has `wpa_supplicant` join `network`, and nothing else.
pub(in crate::daemon) fn join(control: &Control, network: &Saved, schizo: bool) -> io::Result<()> {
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
