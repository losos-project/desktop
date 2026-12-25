//! The policy a ping is answered with: whether the choice screens are on.

use crate::region::Region;

/// Monthly active end users in the EU at which the choice screens turn on
/// by themselves: where the Digital Markets Act starts treating an
/// operating system as a gatekeeper (Art. 3(2)(b)), which then has to show
/// them (Art. 6(3)).
pub const DEFAULT_THRESHOLD: u64 = 45_000_000;

/// A threshold from the environment: a number, or `default` when it is
/// empty or not one.
fn threshold(text: Option<&str>, default: Option<u64>) -> Option<u64> {
    match text.map(str::trim) {
        Some(t) if !t.is_empty() => t.parse().ok().or(default),
        _ => default,
    }
}

/// The policy a client gets back, as JSON.
///
/// Input: six lines. The mode, `on`, `off` or `auto` (anything else is
/// `auto`), so the screens can be forced either way for testing or by
/// choice; the client's region as [`ping`](crate::ping()) named it; the monthly threshold
/// in active EU users ([`DEFAULT_THRESHOLD`] when empty); the daily
/// threshold in EU pings, by distinct user (none when empty); and the
/// monthly and daily EU counts, each empty when there is no store to count
/// in.
///
/// `auto` turns both screens on for a client in the EEA once either count
/// reaches its threshold, and keeps them off while nothing is counted. The
/// region goes back too, so the client knows why.
#[must_use]
pub fn policy(input: &str) -> String {
    let mut lines = input.split('\n');
    let mut next = || lines.next().map(str::trim).filter(|l| !l.is_empty());
    let mode = next().unwrap_or("auto");
    let region = match next() {
        Some("eu") => Region::Eu,
        Some("eea") => Region::Eea,
        _ => Region::Other,
    };
    let monthly_at = threshold(next(), Some(DEFAULT_THRESHOLD));
    let daily_at = threshold(next(), None);
    let monthly = next().and_then(|c| c.parse::<u64>().ok());
    let daily = next().and_then(|c| c.parse::<u64>().ok());
    let reached =
        |count: Option<u64>, at: Option<u64>| count.zip(at).is_some_and(|(count, at)| count >= at);
    let on = match mode {
        "on" => true,
        "off" => false,
        _ => region != Region::Other && (reached(monthly, monthly_at) || reached(daily, daily_at)),
    };
    format!(
        r#"{{"region":"{}","choice_screens":{{"browser":{on},"search":{on}}}}}"#,
        region.as_str()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screens_follow_either_eu_count_in_the_eea_unless_forced() {
        let on = |r: &str| {
            format!(r#"{{"region":"{r}","choice_screens":{{"browser":true,"search":true}}}}"#)
        };
        let off = |r: &str| {
            format!(r#"{{"region":"{r}","choice_screens":{{"browser":false,"search":false}}}}"#)
        };
        assert_eq!(policy("auto\neu\n100\n\n99\n"), off("eu"));
        assert_eq!(policy("auto\neu\n100\n\n100\n"), on("eu"));
        assert_eq!(policy("auto\neea\n100\n\n100\n"), on("eea"));
        assert_eq!(
            policy("auto\nother\n100\n\n100\n"),
            off("other"),
            "the DMA is the EEA's"
        );
        assert_eq!(policy("\neu\n\n\n44999999\n"), off("eu"));
        assert_eq!(policy("\neu\n\n\n45000000\n"), on("eu"));
        assert_eq!(policy("auto\neu\n\n10\n5\n9"), off("eu"));
        assert_eq!(
            policy("auto\neu\n\n10\n5\n10"),
            on("eu"),
            "daily pings past theirs"
        );
        assert_eq!(
            policy("auto\neu\n\n\n5\n999999"),
            off("eu"),
            "no daily threshold unless set"
        );
        assert_eq!(
            policy("auto\neu\n0\n0\n\n"),
            off("eu"),
            "nothing counted is not big"
        );
        assert_eq!(policy("on\nother\n\n\n\n"), on("other"));
        assert_eq!(policy("off\neu\n1\n1\n5\n5"), off("eu"));
        assert_eq!(policy("bogus\nfr\nx\n\n46000000\n"), off("other"));
        assert_eq!(policy("bogus\neu\nx\n\n46000000\n"), on("eu"));
    }
}
