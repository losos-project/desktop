//! A ping: whether it is one, and what it is counted under.

use std::fmt::Write;

use crate::names::ARCH;
use crate::region::Region;

/// Days a month's count is kept for: long enough that the previous month
/// can still be read all through the next one, and no longer.
pub const KEEP_MONTH_DAYS: u32 = 100;

/// Days a day's count is kept for: today's and yesterday's are read.
pub const KEEP_DAY_DAYS: u32 = 3;

/// The days and months a ping is counted in, from the server's date.
#[derive(Debug, PartialEq)]
struct Dates {
    day: String,
    yesterday: String,
    month: String,
    last_month: String,
}

/// [`Dates`] for a `YYYY-MM-DD` date, or `None` for anything else.
fn dates(date: &str) -> Option<Dates> {
    let mut parts = date.split('-');
    let (year, mon, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 || mon.len() != 2 || day.len() != 2 {
        return None;
    }
    let (year, mon, day): (u32, u32, u32) =
        (year.parse().ok()?, mon.parse().ok()?, day.parse().ok()?);
    let days_in = |y: u32, m: u32| match m {
        2 if y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400)) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=12).contains(&mon) || !(1..=days_in(year, mon)).contains(&day) || year == 0 {
        return None;
    }
    let (last_year, last_mon) = if mon == 1 {
        (year - 1, 12)
    } else {
        (year, mon - 1)
    };
    let yesterday = if day == 1 {
        format!(
            "{last_year:04}-{last_mon:02}-{:02}",
            days_in(last_year, last_mon)
        )
    } else {
        format!("{year:04}-{mon:02}-{:02}", day - 1)
    };
    Some(Dates {
        day: format!("{year:04}-{mon:02}-{day:02}"),
        yesterday,
        month: format!("{year:04}-{mon:02}"),
        last_month: format!("{last_year:04}-{last_mon:02}"),
    })
}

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
/// is the `HyperLogLogs` to add the id to, as `key=seconds to keep`, joined by
/// commas. Every user is counted in the month's total and its
/// architecture's; an EU user also in the month's and the day's EU counts.
/// `reads` is four keys, joined by commas, whose counts [`policy`](crate::policy()) wants:
/// this and last month's EU count, today's and yesterday's. The id comes
/// back so that the host adds exactly the string checked here.
#[must_use]
pub fn ping(input: &str) -> String {
    let mut parts = input.splitn(3, '\n');
    let (Some(date), Some(country), Some(body)) = (parts.next(), parts.next(), parts.next()) else {
        return "bad no date".into();
    };
    let Some(Dates {
        day,
        yesterday,
        month,
        last_month,
    }) = dates(date)
    else {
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
    let Some(arch) = arch.filter(|a| *a == ARCH) else {
        return "bad arch".into();
    };
    let region = Region::of(country);
    let (keep_month, keep_day) = (KEEP_MONTH_DAYS * 86_400, KEEP_DAY_DAYS * 86_400);
    let mut adds = format!("actives:{month}={keep_month},actives:{month}:{arch}={keep_month}");
    if region == Region::Eu {
        let _ = write!(
            adds,
            ",actives:{month}:eu={keep_month},actives:{day}:eu={keep_day}"
        );
    }
    format!(
        "count {id} {} {adds} actives:{month}:eu,actives:{last_month}:eu,\
         actives:{day}:eu,actives:{yesterday}:eu",
        region.as_str()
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
                "count {ID} eu actives:2026-10=8640000,actives:2026-10:x86_64=8640000,\
                 actives:2026-10:eu=8640000,actives:2026-10-05:eu=259200 \
                 actives:2026-10:eu,actives:2026-09:eu,actives:2026-10-05:eu,actives:2026-10-04:eu"
            )
        );
        assert_eq!(
            ping(&format!("2027-01-01\nNO\narch=x86_64\nid={ID}")),
            format!(
                "count {ID} eea actives:2027-01=8640000,actives:2027-01:x86_64=8640000 \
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
