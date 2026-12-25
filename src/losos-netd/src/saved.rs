//! The Wi-Fi networks a person saved, one file each under the machine's
//! state disk, and the ones NetworkManager had saved on the host before
//! the host had this machine, read from its keyfiles once.

mod files;
mod keyfile;

pub use files::{load, remove, store};

/// A saved Wi-Fi network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub uuid: String,
    /// What nmcli calls its NAME, the SSID unless set otherwise.
    pub name: String,
    pub ssid: Vec<u8>,
    /// none, wpa-psk, sae or owe.
    pub key_mgmt: String,
    /// required, optional or disable; empty for the default.
    pub pmf: String,
    /// The passphrase, or the raw key as 64 hex digits; empty for none.
    pub psk: String,
}

impl Saved {
    /// The file's text: `key=value` lines, the SSID in hex so any byte
    /// survives.
    #[must_use]
    pub fn to_text(&self) -> String {
        format!(
            "uuid={}\nname={}\nssid={}\nkey-mgmt={}\npmf={}\npsk={}\n",
            self.uuid,
            self.name.replace('\n', " "),
            crate::nmcli::hex(&self.ssid),
            self.key_mgmt,
            self.pmf,
            self.psk.replace('\n', ""),
        )
    }

    /// Reads a file written by [`Saved::to_text`].
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let get = |key: &str| {
            text.lines().find_map(|line| {
                let (k, v) = line.split_once('=')?;
                (k == key).then(|| v.to_owned())
            })
        };
        Some(Self {
            uuid: get("uuid").filter(|u| !u.is_empty())?,
            name: get("name").unwrap_or_default(),
            ssid: unhex(&get("ssid")?)?,
            key_mgmt: get("key-mgmt").unwrap_or_else(|| "none".into()),
            pmf: get("pmf").unwrap_or_default(),
            psk: get("psk").unwrap_or_default(),
        })
    }

    /// The `network={...}` block `wpa_supplicant` would read for it, as the
    /// `SET_NETWORK` pairs that build the same: each a field and its value
    /// in `wpa_supplicant`'s syntax.
    #[must_use]
    pub fn wpa_settings(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![("ssid", crate::nmcli::hex(&self.ssid).to_lowercase())];
        match self.key_mgmt.as_str() {
            "wpa-psk" => {
                out.push(("key_mgmt", "WPA-PSK WPA-PSK-SHA256".into()));
                out.push(("psk", psk_value(&self.psk)));
            }
            "sae" => {
                out.push(("key_mgmt", "SAE".into()));
                out.push(("sae_password", quote(&self.psk)));
                out.push(("ieee80211w", "2".into()));
            }
            "owe" => {
                out.push(("key_mgmt", "OWE".into()));
                out.push(("ieee80211w", "2".into()));
            }
            _ => out.push(("key_mgmt", "NONE".into())),
        }
        match self.pmf.as_str() {
            "required" => out.push(("ieee80211w", "2".into())),
            "optional" => out.push(("ieee80211w", "1".into())),
            "disable" => out.push(("ieee80211w", "0".into())),
            _ => {}
        }
        out
    }
}

/// A passphrase in quotes, or a raw key as it is.
fn psk_value(psk: &str) -> String {
    if psk.len() == 64 && psk.bytes().all(|b| b.is_ascii_hexdigit()) {
        psk.to_owned()
    } else {
        quote(psk)
    }
}

/// A string in `wpa_supplicant`'s quotes. A passphrase is printable ASCII
/// (derisk checks it), and `wpa_supplicant` ends a quoted value at its last
/// quote, so one inside needs no escaping.
fn quote(text: &str) -> String {
    format!("\"{text}\"")
}

/// Hex digits to bytes.
#[must_use]
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}
