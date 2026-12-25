//! The answers about the machine and its cards, and holding a card or the radio.

use losos_netd::nmcli::{Output, Row};

use super::super::link::{disconnect, Kind};
use super::super::State;
use super::{fail, text, Answer};

/// `nmcli general`.
pub(super) fn general(state: &State, out: &Output) -> Answer {
    let row: Row = vec![
        ("RUNNING", "running".into()),
        ("STATE", state.general_state().into()),
        (
            "CONNECTIVITY",
            if state.general_state() == "connected" {
                "full"
            } else {
                "none"
            }
            .into(),
        ),
        ("NETWORKING", "enabled".into()),
        ("WIFI-HW", "enabled".into()),
        (
            "WIFI",
            if state.radio { "enabled" } else { "disabled" }.into(),
        ),
    ];
    text(out, &[row], &["STATE", "CONNECTIVITY", "WIFI"])
}

/// `nmcli device`.
pub(super) fn list(state: &State, out: &Output) -> Answer {
    let rows: Vec<Row> = state
        .links
        .iter()
        .filter(|(_, l)| l.kind != Kind::Static)
        .map(|(name, link)| {
            let connection = match &link.wifi {
                Some((uuid, _, _)) => state
                    .all_saved()
                    .find(|s| &s.uuid == uuid)
                    .map(|s| s.name.clone())
                    .unwrap_or_default(),
                None if link.ipv4.is_some() => format!("Wired connection {name}"),
                None => String::new(),
            };
            vec![
                ("DEVICE", name.clone()),
                (
                    "TYPE",
                    if link.kind == Kind::Wifi {
                        "wifi"
                    } else {
                        "ethernet"
                    }
                    .into(),
                ),
                ("STATE", state.device_state(link).into()),
                ("CONNECTION", connection),
            ]
        })
        .collect();
    text(out, &rows, &["DEVICE", "TYPE", "STATE", "CONNECTION"])
}

/// `nmcli device connect` and `disconnect`.
pub(super) fn connect(state: &mut State, device: &str, connect: bool) -> Answer {
    if !state.links.contains_key(device) {
        return Err(fail(10, format!("Device '{device}' not found.")));
    }
    if !connect {
        disconnect(state, device);
    }
    if let Some(link) = state.links.get_mut(device) {
        link.held = !connect;
    }
    let what = format!(
        "{device}: {}",
        if connect { "connect" } else { "disconnect" }
    );
    state.changed(what);
    Ok(format!(
        "Device '{device}' successfully {}.\n",
        if connect { "activated" } else { "disconnected" }
    ))
}

/// `nmcli radio wifi`.
pub(super) fn radio(state: &mut State, on: Option<bool>) -> Answer {
    match on {
        None => Ok(format!(
            "{}\n",
            if state.radio { "enabled" } else { "disabled" }
        )),
        Some(on) => {
            state.radio = on;
            state.changed(format!("Wi-Fi radio {}", if on { "on" } else { "off" }));
            Ok(String::new())
        }
    }
}
