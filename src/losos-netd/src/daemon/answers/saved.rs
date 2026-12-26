//! The answers about the saved networks: showing, adding, deleting and leaving one.

use std::io::Read;

use losos_netd::nmcli::{self, Add, Key, Output, Row};
use losos_netd::saved::{self, Saved};

use super::super::files::{read, state_dir};
use super::super::link::disconnect;
use super::super::State;
use super::{fail, text, Answer};

/// `nmcli connection`.
pub(super) fn list(state: &State, out: &Output) -> Answer {
    let rows: Vec<Row> = state
        .all_saved()
        .map(|s| {
            let device = state.active_on(&s.uuid).unwrap_or("").to_owned();
            vec![
                ("NAME", s.name.clone()),
                ("UUID", s.uuid.clone()),
                ("TYPE", "802-11-wireless".into()),
                ("DEVICE", device.clone()),
                (
                    "ACTIVE",
                    if device.is_empty() { "no" } else { "yes" }.into(),
                ),
            ]
        })
        .collect();
    text(out, &rows, &["NAME", "UUID", "TYPE", "DEVICE"])
}

/// `nmcli connection show`.
pub(super) fn show(state: &State, out: &Output, key: &Key) -> Answer {
    let s = state
        .find(key)
        .ok_or_else(|| fail(10, "no such connection profile."))?;
    let row: Row = vec![
        ("connection.id", s.name.clone()),
        ("connection.uuid", s.uuid.clone()),
        ("connection.type", "802-11-wireless".into()),
        (
            "802-11-wireless.ssid",
            String::from_utf8_lossy(&s.ssid).into_owned(),
        ),
        ("802-11-wireless-security.key-mgmt", s.key_mgmt.clone()),
    ];
    let mut out = out.clone();
    // `-g` of one property prints its value alone, unescaped, as
    // nmcli does for a setting.
    if out.values_only && out.fields.as_ref().is_some_and(|f| f.len() == 1) {
        let field = &out.fields.as_ref().unwrap()[0];
        return row
            .iter()
            .find(|(k, _)| k == field)
            .map(|(_, v)| format!("{v}\n"))
            .ok_or_else(|| fail(2, format!("invalid field '{field}'")));
    }
    out.terse = out.terse || out.values_only;
    nmcli::format(
        &[row],
        &out,
        &[
            "connection.id",
            "connection.uuid",
            "connection.type",
            "802-11-wireless.ssid",
        ],
    )
    .map_err(|e| fail(2, e))
}

/// `nmcli connection add`.
pub(super) fn add(state: &mut State, add: &Add) -> Answer {
    let Add {
        name,
        ssid,
        save,
        key_mgmt,
        pmf,
        psk,
        ..
    } = add;
    let network = Saved {
        uuid: new_uuid(),
        name: name.clone().unwrap_or_else(|| ssid.clone()),
        ssid: ssid.as_bytes().to_vec(),
        key_mgmt: key_mgmt.clone().unwrap_or_else(|| "none".into()),
        pmf: pmf.clone().unwrap_or_default(),
        psk: psk.clone().unwrap_or_default(),
    };
    if *save {
        saved::store(&state_dir(&state.config), &network)
            .map_err(|e| fail(4, format!("cannot save the connection: {e}")))?;
        state.saved.push(network.clone());
    } else {
        state.unsaved.push(network.clone());
    }
    state.changed(format!("{}: added", network.name));
    Ok(format!(
        "Connection '{}' ({}) successfully added.\n",
        network.name, network.uuid
    ))
}

/// `nmcli connection delete`.
pub(super) fn delete(state: &mut State, key: &Key) -> Answer {
    let s = state
        .find(key)
        .ok_or_else(|| fail(10, "no such connection profile."))?;
    if let Some(device) = state.active_on(&s.uuid).map(str::to_owned) {
        disconnect(state, &device);
    }
    saved::remove(&state_dir(&state.config), &s.uuid)
        .map_err(|e| fail(4, format!("cannot delete the connection: {e}")))?;
    state.saved.retain(|x| x.uuid != s.uuid);
    state.unsaved.retain(|x| x.uuid != s.uuid);
    state.changed(format!("{}: deleted", s.name));
    Ok(format!(
        "Connection '{}' ({}) successfully deleted.\n",
        s.name, s.uuid
    ))
}

/// `nmcli connection down`.
pub(super) fn down(state: &mut State, key: &Key) -> Answer {
    let s = state
        .find(key)
        .ok_or_else(|| fail(10, "no such connection profile."))?;
    let device = state
        .active_on(&s.uuid)
        .map(str::to_owned)
        .ok_or_else(|| fail(10, format!("'{}' is not an active connection.", s.name)))?;
    disconnect(state, &device);
    if let Some(link) = state.links.get_mut(&device) {
        link.held = true;
    }
    Ok(format!(
        "Connection '{}' successfully deactivated.\n",
        s.name
    ))
}

fn new_uuid() -> String {
    read("/proc/sys/kernel/random/uuid").unwrap_or_else(|| format!("{:x}", rand_u64()))
}

fn rand_u64() -> u64 {
    let mut bytes = [0u8; 8];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    }
    u64::from_ne_bytes(bytes)
}
