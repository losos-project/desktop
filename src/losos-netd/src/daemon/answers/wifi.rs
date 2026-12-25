//! The answers about Wi-Fi: scanning, the networks in reach, and joining one.

use std::sync::MutexGuard;
use std::time::{Duration, Instant};

use losos_netd::nmcli::{self, Key, Output, Row};
use losos_netd::saved;
use losos_netd::wpa::{self, Control};

use super::super::files::state_dir;
use super::super::wifi::join;
use super::super::{Shared, State};
use super::{fail, text, Answer};

/// `nmcli device wifi rescan`.
pub(super) fn rescan(
    shared: &Shared,
    mut state: MutexGuard<State>,
    ifname: Option<&str>,
) -> Answer {
    let name = state.first_wifi(ifname).map_err(|e| fail(10, e))?;
    if let Some(link) = state.links.get_mut(&name) {
        link.last_scan = None;
    }
    drop(state);
    shared.changed.notify_all();
    if let Ok(control) = Control::open(&name) {
        let _ = control.request("SCAN");
    }
    Ok(String::new())
}

/// `nmcli device wifi`.
pub(super) fn list(state: &State, out: &Output, ifname: Option<&str>, rescan: bool) -> Answer {
    let name = state.first_wifi(ifname).map_err(|e| fail(10, e))?;
    if rescan {
        if let Ok(control) = Control::open(&name) {
            let _ = control.request("SCAN");
        }
    }
    let link = &state.links[&name];
    let current = link
        .wifi
        .as_ref()
        .filter(|(_, _, j)| *j)
        .and_then(|(uuid, _, _)| {
            state
                .all_saved()
                .find(|s| &s.uuid == uuid)
                .map(|s| s.ssid.clone())
        });
    let mut aps = link.scan.clone();
    aps.sort_by_key(|a| std::cmp::Reverse(a.signal));
    let rows: Vec<Row> = aps
        .iter()
        .map(|ap| {
            let in_use = current.as_ref() == Some(&ap.ssid);
            vec![
                ("IN-USE", if in_use { "*" } else { " " }.into()),
                ("BSSID", ap.bssid.to_uppercase()),
                ("SSID", String::from_utf8_lossy(&ap.ssid).into_owned()),
                ("SSID-HEX", nmcli::hex(&ap.ssid)),
                ("MODE", "Infra".into()),
                ("CHAN", wpa::channel(ap.frequency).to_string()),
                ("FREQ", format!("{} MHz", ap.frequency)),
                ("RATE", String::new()),
                ("SIGNAL", ap.signal.to_string()),
                ("BARS", nmcli::bars(ap.signal).into()),
                ("SECURITY", ap.security.clone()),
                ("DEVICE", name.clone()),
            ]
        })
        .collect();
    text(
        out,
        &rows,
        &[
            "IN-USE", "BSSID", "SSID", "MODE", "CHAN", "RATE", "SIGNAL", "BARS", "SECURITY",
        ],
    )
}

/// `nmcli connection up`, with the passwd-file's text when one was given.
/// Answers once it is joined, has failed, or `wait` seconds have passed.
pub(super) fn up(
    shared: &Shared,
    mut state: MutexGuard<State>,
    key: &Key,
    secret: Option<&str>,
    wait: Option<u32>,
) -> Answer {
    let mut s = state
        .find(key)
        .ok_or_else(|| fail(10, "no such connection profile."))?;
    if let Some(secret) = secret {
        if let Some(psk) = nmcli::passwd_file_psk(secret) {
            s.psk = psk;
            if state.saved.iter().any(|x| x.uuid == s.uuid) {
                saved::store(&state_dir(&state.config), &s)
                    .map_err(|e| fail(4, format!("cannot save the connection: {e}")))?;
            }
            let state = &mut *state;
            for list in [&mut state.saved, &mut state.unsaved] {
                for x in list.iter_mut().filter(|x| x.uuid == s.uuid) {
                    x.psk.clone_from(&s.psk);
                }
            }
        }
    }
    let device = state.first_wifi(None).map_err(|e| fail(10, e))?;
    let schizo = state.schizo_on();
    state.failed.remove(&s.uuid);
    let control = Control::open(&device).map_err(|_| {
        fail(
            4,
            "Connection activation failed: the Wi-Fi card is not ready",
        )
    })?;
    join(&control, &s, schizo)
        .map_err(|e| fail(4, format!("Connection activation failed: {e}")))?;
    if let Some(link) = state.links.get_mut(&device) {
        link.wifi = Some((s.uuid.clone(), Instant::now(), false));
        link.held = false;
    }
    let what = format!("{device}: joining {}", s.name);
    state.changed(what);
    drop(state);
    let deadline = Instant::now() + Duration::from_secs(u64::from(wait.unwrap_or(90)));
    loop {
        {
            let state = shared.state.lock().unwrap();
            match state.links.get(&device).and_then(|l| l.wifi.clone()) {
                Some((uuid, _, true)) if uuid == s.uuid => {
                    return Ok("Connection successfully activated.\n".to_owned());
                }
                Some((uuid, _, _)) if uuid == s.uuid => {}
                _ => {
                    return Err(fail(
                        4,
                        "Connection activation failed: (7) Secrets were required, but not provided.",
                    ));
                }
            }
        }
        if Instant::now() >= deadline {
            return Err(fail(3, "Timeout expired"));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}
