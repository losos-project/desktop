//! NetworkManager's keyfiles, as the host kept its Wi-Fi networks before.

use super::Saved;

impl Saved {
    /// Reads a NetworkManager keyfile for a Wi-Fi connection: its
    /// `[connection]` id and uuid, `[wifi]` ssid and `[wifi-security]`
    /// key-mgmt, pmf and psk. Anything else (802.1X, a VPN, a wired
    /// profile) is not one this machine joins, and gives nothing.
    pub fn from_keyfile(text: &str) -> Option<Self> {
        let mut section = String::new();
        let mut get = std::collections::HashMap::new();
        for line in text.lines() {
            let line = line.trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                name.clone_into(&mut section);
            } else if let Some((k, v)) = line.split_once('=') {
                get.insert(format!("{section}.{}", k.trim()), v.to_owned());
            }
        }
        let kind = get.get("connection.type")?;
        if kind != "wifi" && kind != "802-11-wireless" {
            return None;
        }
        let key_mgmt = get
            .get("wifi-security.key-mgmt")
            .cloned()
            .unwrap_or_else(|| "none".into());
        if !matches!(key_mgmt.as_str(), "none" | "wpa-psk" | "sae" | "owe") {
            return None;
        }
        let pmf = match get.get("wifi-security.pmf").map(String::as_str) {
            Some("1") => "disable",
            Some("2") => "optional",
            Some("3") => "required",
            _ => "",
        };
        Some(Self {
            uuid: get.get("connection.uuid")?.clone(),
            name: get.get("connection.id").cloned().unwrap_or_default(),
            ssid: keyfile_ssid(get.get("wifi.ssid")?),
            key_mgmt,
            pmf: pmf.into(),
            psk: get.get("wifi-security.psk").cloned().unwrap_or_default(),
        })
    }
}

/// A keyfile's SSID: the text itself, or `a;b;c;` decimal bytes.
fn keyfile_ssid(value: &str) -> Vec<u8> {
    let numbers = value.split(';').filter(|p| !p.is_empty());
    match numbers.map(str::parse).collect::<Result<Vec<u8>, _>>() {
        Ok(bytes) if value.ends_with(';') => bytes,
        _ => value.as_bytes().to_vec(),
    }
}
