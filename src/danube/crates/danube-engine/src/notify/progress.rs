//! How far a download is, in a person's words: sizes, speeds and percent.

/// `n` bytes for a person: "812 kB", "12.4 MB", "1.07 GB", in the decimal
/// units browsers and file managers use.
fn size(n: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "kB", "MB", "GB", "TB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    match unit {
        0 => format!("{n} bytes"),
        _ if value < 10.0 => format!("{value:.2} {}", UNITS[unit]),
        _ if value < 100.0 => format!("{value:.1} {}", UNITS[unit]),
        _ => format!("{value:.0} {}", UNITS[unit]),
    }
}

/// The running card's body: how much of how much, how fast, over how many
/// connections (aria2's; WebKit's own transfer says none).
pub fn progress_body(received: u64, total: Option<u64>, speed: Option<u64>, connections: Option<u32>) -> String {
    let mut parts = vec![match total {
        Some(total) => format!("{} of {}", size(received), size(total)),
        None => size(received),
    }];
    if let Some(speed) = speed.filter(|&s| s > 0) {
        parts.push(format!("{}/s", size(speed)));
    }
    match connections {
        Some(1) => parts.push("1 connection".into()),
        Some(n) if n > 1 => parts.push(format!("{n} connections")),
        _ => {}
    }
    parts.join(" · ")
}

/// 0 to 100, when the size is known.
pub fn percent(received: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|&t| t > 0)?;
    Some((received.min(total) * 100 / total) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_a_file_manager() {
        assert_eq!(size(0), "0 bytes");
        assert_eq!(size(999), "999 bytes");
        assert_eq!(size(1_234), "1.23 kB");
        assert_eq!(size(12_400_000), "12.4 MB");
        assert_eq!(size(812_000), "812 kB");
        assert_eq!(size(1_070_000_000), "1.07 GB");
    }

    #[test]
    fn bodies_say_what_is_known() {
        assert_eq!(
            progress_body(12_400_000, Some(80_000_000), Some(4_200_000), Some(16)),
            "12.4 MB of 80.0 MB · 4.20 MB/s · 16 connections"
        );
        assert_eq!(progress_body(500, None, None, None), "500 bytes");
        assert_eq!(percent(50, Some(200)), Some(25));
        assert_eq!(percent(300, Some(200)), Some(100));
        assert_eq!(percent(1, None), None);
    }
}
