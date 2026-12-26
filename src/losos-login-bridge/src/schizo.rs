//! Schizo mode, as the box hands it to this computer (dasmatus/losos
//! `backend/src/schizo.rs`). **Not connected yet: nothing calls [`step`]**,
//! so a joined computer does not follow its box (docs/not-done.md).
//!
//! Before it is, [`apply`] must turn off only what it turned on itself:
//! the box answers "off" when it knows nothing of schizo mode, and the
//! person's own choice would end with it, their traffic leaving Tor unasked.
//! [`local`] also has to read the flag as nixos/modules/schizo.nix leaves it,
//! an empty file that is there or not.
//!
//! The check-in is `POST /api/login-devices/self`, authenticated by the
//! directory token ([`crate::DIRECTORY_TOKEN_FILE`]) as a Bearer, which
//! nginx lets through without LosOS Login and lososd throttles like the
//! spare key. It is a public route on the box, so a computer away from the
//! office still hears of a change. The box answers with the policy: whether
//! schizo mode is on, and, while it is, the Tor addresses of the box and of
//! the owner's other computers, so the computers can reach each other over
//! Tor.
//!
//! This module follows the setting and nothing more. The duress code and
//! the wipe it orders are not acted on here.

use std::{path::Path, process::Command};

use serde::Deserialize;
use serde_json::json;

use crate::{
    join::{Joined, Way},
    tls, Error,
};

/// The command that turns this computer's Tor gateway on and off
/// (nixos/modules/schizo.nix). `step` runs `<command> on` or `<command> off`.
pub const SWITCH: &str = "losos-schizo";

/// What the box tells a computer that checked in. Only the parts this
/// computer follows; the duress hash and the wipe order are read past.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Policy {
    /// Whether schizo mode is on, which this computer matches.
    #[serde(default)]
    pub on: bool,
    /// While schizo mode is on, where the box and the owner's other
    /// computers can be reached on Tor.
    #[serde(default)]
    pub peers: Vec<Peer>,
}

/// One device's Tor address, as the box lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Peer {
    /// `box`, or the other computer's directory id.
    pub id: String,
    pub name: String,
    pub onion: String,
}

/// What the local Tor gateway is doing, read from the switch's flag so a
/// check-in that agrees with it runs nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Local {
    On,
    Off,
}

/// Whether schizo mode is on locally, from the flag the switch keeps
/// (nixos/modules/schizo.nix writes `/var/lib/losos/schizo`). A missing flag
/// is off, the state a fresh computer boots in.
#[must_use]
pub fn local(flag: &Path) -> Local {
    match std::fs::read_to_string(flag) {
        Ok(s) if s.trim() == "on" => Local::On,
        _ => Local::Off,
    }
}

/// Checks in with the box and returns its policy. `onion` is this computer's
/// own Tor address, when it has one, which the box passes to the others.
///
/// # Errors
/// When the box answers on none of its ways, or not with a policy.
pub fn check_in(joined: &Joined, token: &str, onion: Option<&str>) -> Result<Policy, Error> {
    let body = match onion {
        Some(o) => json!({ "onion": o }),
        None => json!({}),
    };
    // The company network first, then the box's public name: whichever
    // answers. A computer in schizo mode routes both through its own Tor,
    // so the check-in keeps working once the gateway is up.
    let mut last = Error::new("the box has no address this computer knows");
    for way in joined.ways() {
        let agent = match &way {
            Way::Local { certificate, .. } => match tls::pinned(certificate) {
                Ok(a) => a,
                Err(e) => {
                    last = e;
                    continue;
                }
            },
            Way::Public { .. } => tls::agent(),
        };
        match agent
            .post(&format!("{}/api/login-devices/self", way.base()))
            .set("Authorization", &format!("Bearer {token}"))
            .send_json(body.clone())
        {
            Ok(response) => return Ok(response.into_json()?),
            Err(e) => last = e.into(),
        }
    }
    Err(last)
}

/// Brings the local Tor gateway in line with `policy`. Returns whether it
/// changed anything, so the sync pass can log only a real switch.
///
/// # Errors
/// When `switch` cannot be run or fails.
pub fn apply(policy: &Policy, flag: &Path, switch: &str) -> Result<bool, Error> {
    let want = if policy.on { Local::On } else { Local::Off };
    if local(flag) == want {
        return Ok(false);
    }
    let arg = match want {
        Local::On => "on",
        Local::Off => "off",
    };
    let status = Command::new(switch).arg(arg).status()?;
    if !status.success() {
        return Err(Error::new(format!("{switch} {arg} exited with {status}")));
    }
    Ok(true)
}

/// One sync pass's schizo step, for [`crate::sync`] once it has the token:
/// check in and follow the setting.
///
/// # Errors
/// When the check-in or the switch fails. The caller logs it and carries on.
pub fn step(joined: &Joined, token: &str, flag: &Path, onion: Option<&str>) -> Result<bool, Error> {
    let policy = check_in(joined, token, onion)?;
    apply(&policy, flag, SWITCH)
}
