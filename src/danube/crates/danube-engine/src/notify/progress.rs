//! How far a download is, in a person's words: sizes, speeds and percent.

use losos_words::t;

/// `n` bytes for a person: "812 kB", "12.4 MB", "1.07 GB", in the decimal
/// units browsers and file managers use.
fn size(n: u64) -> String {
    let (one, unit) = match n {
        0..1_000 => return t!("%{count} bytes", count = n),
        1_000..1_000_000 => (1_000, "kB"),
        1_000_000..1_000_000_000 => (1_000_000, "MB"),
        1_000_000_000..1_000_000_000_000 => (1_000_000_000, "GB"),
        _ => (1_000_000_000_000, "TB"),
    };
    // Three digits, or every one of a longer number.
    let (parts, decimals) = match n / one {
        0..10 => (100, 2),
        10..100 => (10, 1),
        _ => return format!("{} {unit}", rounded(n, one)),
    };
    let count = rounded(n, one / parts);
    format!("{}.{:0decimals$} {unit}", count / parts, count % parts)
}

/// How many times `step` goes into `n`, to the nearest.
fn rounded(n: u64, step: u64) -> u64 {
    n.saturating_add(step / 2) / step
}

/// The running card's body: how much of how much, how fast, over how many
/// connections (aria2's; WebKit's own transfer says none).
pub fn progress_body(received: u64, total: Option<u64>, speed: Option<u64>, connections: Option<u32>) -> String {
    let mut parts = vec![match total {
        Some(total) => t!(
            "%{have} of %{whole}",
            have = size(received),
            whole = size(total)
        ),
        None => size(received),
    }];
    if let Some(speed) = speed.filter(|&s| s > 0) {
        parts.push(t!("%{size}/s", size = size(speed)));
    }
    match connections {
        Some(1) => parts.push(t!("1 connection").into()),
        Some(n) if n > 1 => parts.push(t!("%{count} connections", count = n)),
        _ => {}
    }
    parts.join(" · ")
}

/// 0 to 100, when the size is known.
pub fn percent(received: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|&t| t > 0)?;
    u8::try_from(received.min(total) * 100 / total).ok()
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
        assert_eq!(size(9_999), "10.00 kB");
        assert_eq!(size(99_960), "100.0 kB");
        assert_eq!(size(999_600), "1000 kB");
        assert_eq!(size(1_234_000_000_000_000), "1234 TB");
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
