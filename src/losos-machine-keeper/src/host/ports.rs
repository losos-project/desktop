//! The computer's ends of a machine's network cards: a tap device each, on a
//! bridge, which only the machine's account can open.

use super::Tool;
use crate::{Error, Result, definition::Card};

/// The computer's ends of a machine's network cards.
pub struct Ports;

impl Ports {
    /// What the port of the card with this MAC address is called: `vnet`, as
    /// libvirt's were, for the rules that know a machine's port by its name.
    #[must_use]
    pub fn name(mac: &str) -> String {
        // Three bytes are QEMU's own, and the others name the card.
        let digits: String = mac.split(':').collect();
        format!("vnet{}", &digits[digits.len().saturating_sub(8)..])
    }

    /// Makes the port of `card` for the account `user`, and gives its name.
    ///
    /// # Errors
    /// There is no such bridge, or the port is there already.
    pub fn make(card: &Card, user: u32) -> Result<String> {
        let missing = || Error::Definition("a network card has no MAC address".to_owned());
        let mac = card.mac.as_deref().ok_or_else(missing)?;
        let name = Ports::name(mac);
        Ports::remove(&name);
        let user = user.to_string();
        Tool::run(
            "ip",
            &[
                "tuntap", "add", "dev", &name, "mode", "tap", "user", &user, "vnet_hdr",
            ],
        )?;
        // It starts with fe, so that the bridge never takes it for its own.
        let address = format!("fe{}", mac.get(2..).unwrap_or_default());
        Tool::run("ip", &["link", "set", &name, "address", &address])?;
        Tool::run("ip", &["link", "set", &name, "master", &card.bridge, "up"])?;
        Ok(name)
    }

    /// Takes a port away.
    pub fn remove(name: &str) {
        Tool::attempt("ip", &["link", "del", name]);
    }
}
