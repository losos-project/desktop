//! What `wpa_supplicant` found on the air, in nmcli's words.

/// An access point from `SCAN_RESULTS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessPoint {
    pub bssid: String,
    pub frequency: u32,
    /// From 0 to 100, as NetworkManager reports it.
    pub signal: u8,
    /// nmcli's SECURITY: `WPA2`, `WPA2 WPA3`, `WPA2 802.1X`, `OWE`, empty
    /// for an open network.
    pub security: String,
    pub ssid: Vec<u8>,
}

/// NetworkManager's quality for a signal level in dBm: -40 or better is
/// 100, -100 or worse is 0.
#[must_use]
pub fn quality(dbm: i32) -> u8 {
    let quality = if dbm >= 0 {
        dbm.min(100)
    } else {
        let below = -40 - dbm.clamp(-100, -40);
        100 - (100 * below) / 60
    };
    u8::try_from(quality).unwrap_or(0)
}

/// nmcli's SECURITY words for `wpa_supplicant`'s flags, such as
/// `[WPA2-PSK+SAE-CCMP][ESS]`.
#[must_use]
pub fn security(flags: &str) -> String {
    let mut words: Vec<&str> = Vec::new();
    let mut add = |w: &'static str| {
        if !words.contains(&w) {
            words.push(w);
        }
    };
    for flag in flags.split(['[', ']']).filter(|f| !f.is_empty()) {
        if flag == "WEP" {
            add("WEP");
            continue;
        }
        let (wpa1, rest) = if let Some(rest) = flag.strip_prefix("WPA-") {
            (true, rest)
        } else if let Some(rest) = flag
            .strip_prefix("WPA2-")
            .or_else(|| flag.strip_prefix("RSN-"))
        {
            (false, rest)
        } else {
            continue;
        };
        let mgmt = rest.split('-').next().unwrap_or("");
        for m in mgmt.split('+') {
            match m {
                "PSK" | "PSK-SHA256" => add(if wpa1 { "WPA1" } else { "WPA2" }),
                "SAE" | "FT/SAE" => add("WPA3"),
                "EAP" | "EAP-SHA256" | "FT/EAP" => {
                    add(if wpa1 { "WPA1" } else { "WPA2" });
                    add("802.1X");
                }
                "OWE" => add("OWE"),
                _ => {}
            }
        }
    }
    let order = ["WEP", "WPA1", "WPA2", "WPA3", "OWE", "802.1X"];
    words.sort_by_key(|w| order.iter().position(|o| o == w));
    words.join(" ")
}

/// `wpa_supplicant`'s escaped SSID text (`\xNN`, `\\`, `\"`, `\e`, `\n`,
/// `\r`, `\t`) back to its bytes.
#[must_use]
pub fn unescape(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut left = text.as_bytes();
    while let Some((&first, after)) = left.split_first() {
        let (byte, rest) = escaped(left).unwrap_or((first, after));
        out.push(byte);
        left = rest;
    }
    out
}

/// The byte that the escape at the start of `text` stands for, and what comes
/// after it; None when no escape is there.
fn escaped(text: &[u8]) -> Option<(u8, &[u8])> {
    match text {
        [b'\\', b'x', high, low, rest @ ..] => {
            let digits = [*high, *low];
            let digits = std::str::from_utf8(&digits).ok()?;
            Some((u8::from_str_radix(digits, 16).ok()?, rest))
        }
        [b'\\', b'n', rest @ ..] => Some((b'\n', rest)),
        [b'\\', b'r', rest @ ..] => Some((b'\r', rest)),
        [b'\\', b't', rest @ ..] => Some((b'\t', rest)),
        [b'\\', b'e', rest @ ..] => Some((0x1b, rest)),
        [b'\\', c @ (b'\\' | b'"'), rest @ ..] => Some((*c, rest)),
        _ => None,
    }
}

/// `SCAN_RESULTS`: a header, then a tab-separated line per access point.
#[must_use]
pub fn parse_scan(text: &str) -> Vec<AccessPoint> {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let mut parts = line.splitn(5, '\t');
            let bssid = parts.next()?.to_owned();
            let frequency = parts.next()?.parse().ok()?;
            let level: i32 = parts.next()?.parse().ok()?;
            let flags = parts.next()?;
            let ssid = unescape(parts.next().unwrap_or(""));
            Some(AccessPoint {
                bssid,
                frequency,
                signal: quality(level),
                security: security(flags),
                ssid,
            })
        })
        .collect()
}

/// The channel for a frequency in MHz, as nmcli's CHAN shows it.
#[must_use]
pub fn channel(frequency: u32) -> u32 {
    match frequency {
        2484 => 14,
        2412..=2472 => (frequency - 2407) / 5,
        5000..=5900 => (frequency - 5000) / 5,
        5955..=7115 => (frequency - 5950) / 5,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_scan() {
        let text = "bssid / frequency / signal level / flags / ssid\n\
                aa:bb:cc:dd:ee:01\t2437\t-52\t[WPA2-PSK-CCMP][ESS]\tHome\n\
                aa:bb:cc:dd:ee:02\t5180\t-71\t[WPA2-PSK+SAE-CCMP][ESS]\tCaf\\xc3\\xa9 \\\"A\\\"\n\
                aa:bb:cc:dd:ee:03\t2412\t-90\t[ESS]\t\n";
        let aps = parse_scan(text);
        assert_eq!(aps.len(), 3);
        assert_eq!(aps[0].ssid, b"Home");
        assert_eq!(aps[0].security, "WPA2");
        assert_eq!(aps[0].signal, 80);
        assert_eq!(aps[1].ssid, "Café \"A\"".as_bytes());
        assert_eq!(aps[1].security, "WPA2 WPA3");
        assert_eq!(aps[2].security, "");
        assert!(aps[2].ssid.is_empty());
    }

    #[test]
    fn unescapes_only_what_is_escaped() {
        assert_eq!(unescape("\\x41\\n\\r\\t\\e\\\\"), b"A\n\r\t\x1b\\");
        // No two hex digits: the text stays as it is, whatever follows.
        for text in ["\\xa\u{e9}", "\\x\u{20ac}", "\\\u{e9}", "\\x4", "\\x", "\\"] {
            assert_eq!(unescape(text), text.as_bytes(), "{text}");
        }
    }

    #[test]
    fn names_security_like_nmcli() {
        assert_eq!(security("[WPA-PSK-TKIP][WPA2-PSK-CCMP][ESS]"), "WPA1 WPA2");
        assert_eq!(security("[WPA2-SAE-CCMP][ESS]"), "WPA3");
        assert_eq!(security("[WPA2-EAP-CCMP][ESS]"), "WPA2 802.1X");
        assert_eq!(security("[RSN-OWE-CCMP][ESS]"), "OWE");
        assert_eq!(security("[WEP][ESS]"), "WEP");
    }

    #[test]
    fn signal_and_channel() {
        assert_eq!(quality(-40), 100);
        assert_eq!(quality(-100), 0);
        assert_eq!(quality(-30), 100);
        assert_eq!(quality(-70), 50);
        assert_eq!(channel(2437), 6);
        assert_eq!(channel(5180), 36);
    }
}
