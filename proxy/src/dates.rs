//! The day and month a ping is counted in, the ones before, and the names of
//! their counts.

use crate::names::ARCH;
use crate::ping::{KEEP_DAY_DAYS, KEEP_MONTH_DAYS};
use crate::region::Region;

/// The days and months a ping is counted in, from the server's date.
#[derive(Debug, PartialEq)]
pub struct Dates {
    day: String,
    yesterday: String,
    month: String,
    last_month: String,
}

impl Dates {
    /// Those of a `YYYY-MM-DD` date, or `None` for anything else.
    pub(crate) fn of(date: &str) -> Option<Dates> {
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

    /// `<kept> <shown>`, or an empty string for what is no date. `kept` is
    /// every count the host holds, as `key=seconds the store keeps it`: this
    /// month's and the last one's, today's and yesterday's. `shown` is what
    /// anyone may see: everyone this month and everyone today.
    #[must_use]
    pub fn counts(date: &str) -> String {
        let Some(dates) = Dates::of(date) else {
            return String::new();
        };
        let (month_secs, day_secs) = (KEEP_MONTH_DAYS * 86_400, KEEP_DAY_DAYS * 86_400);
        let months = [&dates.month, &dates.last_month].map(|month| {
            format!(
                "actives:{month}={month_secs},actives:{month}:{ARCH}={month_secs},\
                 actives:{month}:eu={month_secs}"
            )
        });
        let days = [&dates.day, &dates.yesterday]
            .map(|day| format!("actives:{day}={day_secs},actives:{day}:eu={day_secs}"));
        let (months, days) = (months.join(","), days.join(","));
        format!(
            "{months},{days} actives:{},actives:{}",
            dates.month, dates.day
        )
    }

    /// The counts a ping from `region` is added to: the month's, its
    /// architecture's and the day's, and from the EU also the EU's of both.
    pub(crate) fn adds(&self, region: Region) -> String {
        let (month, day) = (&self.month, &self.day);
        let everyone = format!("actives:{month},actives:{month}:{ARCH},actives:{day}");
        match region {
            Region::Eu => format!("{everyone},actives:{month}:eu,actives:{day}:eu"),
            _ => everyone,
        }
    }

    /// The EU's counts, which the policy depends on: this and last month's,
    /// today's and yesterday's.
    pub(crate) fn reads(&self) -> String {
        [&self.month, &self.last_month, &self.day, &self.yesterday]
            .map(|date| format!("actives:{date}:eu"))
            .join(",")
    }
}

#[cfg(test)]
mod tests;
