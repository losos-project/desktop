//! A ping: whether it is one, and what it is counted under.

use crate::dates::Dates;
use crate::names::ARCH;
use crate::region::Region;

/// Days a month's count is kept for: long enough that the previous month
/// can still be read all through the next one, and no longer.
pub const KEEP_MONTH_DAYS: u32 = 100;

/// Days a day's count is kept for: today's and yesterday's are read.
pub const KEEP_DAY_DAYS: u32 = 3;

/// Check a ping and say what to count it under.
///
/// Input: the server's date as `YYYY-MM-DD`, the country code the edge
/// network gives for the request (empty if none), then the request body,
/// which is `key=value` lines: `id` (64 lowercase hex digits, the client's
/// SHA-256 of its secret and the month) and `arch`. Unknown keys are
/// ignored, so a newer client can add one without older proxies refusing
/// it.
///
/// Output: `count <id> <region> <adds> <reads>`, or `bad <reason>`. `adds`
/// is the counts to add the id to, joined by commas: the month's, its
/// architecture's and the day's, and for an EU user also the EU's of both.
/// `reads` is four keys, joined by commas, whose counts [`policy`](crate::policy()) wants:
/// this and last month's EU count, today's and yesterday's. The id comes
/// back so that the host adds exactly the string checked here.
#[must_use]
pub fn ping(input: &str) -> String {
    let mut parts = input.splitn(3, '\n');
    let (Some(date), Some(country), Some(body)) = (parts.next(), parts.next(), parts.next()) else {
        return "bad no date".into();
    };
    let Some(dates) = Dates::of(date) else {
        return "bad date".into();
    };
    let (mut id, mut arch) = (None, None);
    for line in body.lines() {
        match line.split_once('=') {
            Some(("id", v)) => id = Some(v.trim()),
            Some(("arch", v)) => arch = Some(v.trim()),
            _ => {}
        }
    }
    let is_id = |s: &str| s.len() == 64 && s.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    let Some(id) = id.filter(|i| is_id(i)) else {
        return "bad id".into();
    };
    if arch != Some(ARCH) {
        return "bad arch".into();
    }
    let region = Region::of(country);
    format!(
        "count {id} {} {} {}",
        region.as_str(),
        dates.adds(region),
        dates.reads()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn a_ping_counts_under_its_day_month_arch_and_region() {
        assert_eq!(
            ping(&format!("2026-10-05\nSK\nid={ID}\narch=x86_64\nnew=1\n")),
            format!(
                "count {ID} eu actives:2026-10,actives:2026-10:x86_64,actives:2026-10-05,\
                 actives:2026-10:eu,actives:2026-10-05:eu \
                 actives:2026-10:eu,actives:2026-09:eu,actives:2026-10-05:eu,actives:2026-10-04:eu"
            )
        );
        assert_eq!(
            ping(&format!("2027-01-01\nNO\narch=x86_64\nid={ID}")),
            format!(
                "count {ID} eea actives:2027-01,actives:2027-01:x86_64,actives:2027-01-01 \
                 actives:2027-01:eu,actives:2026-12:eu,actives:2027-01-01:eu,actives:2026-12-31:eu"
            )
        );
        assert!(
            ping(&format!("2028-03-01\n\nid={ID}\narch=x86_64"))
                .starts_with(&format!("count {ID} other "))
        );
        assert!(
            ping(&format!("2028-03-01\n\nid={ID}\narch=x86_64")).ends_with("actives:2028-02-29:eu")
        );
        assert!(
            ping(&format!("2100-03-01\n\nid={ID}\narch=x86_64")).ends_with("actives:2100-02-28:eu")
        );
    }

    #[test]
    fn a_crafted_ping_is_refused() {
        for input in [
            format!("2026-10-05\nDE\nid={}\narch=x86_64", ID.to_uppercase()),
            format!("2026-10-05\nDE\nid={}\narch=x86_64", &ID[1..]),
            format!("2026-10-05\nDE\nid={ID} x\narch=x86_64"),
            format!("2026-10-05\nDE\nid={ID}\narch=riscv64"),
            format!("2026-10-05\nDE\nid={ID}"),
            format!("2026-13-01\nDE\nid={ID}\narch=x86_64"),
            format!("2026-02-30\nDE\nid={ID}\narch=x86_64"),
            format!("2026-10\nDE\nid={ID}\narch=x86_64"),
            format!("id={ID}"),
        ] {
            assert!(ping(&input).starts_with("bad "), "{input}");
        }
    }
}
