//! The day and month a ping is counted in, the ones before, and the names of
//! their counts.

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
    /// anyone may see: the pings this month and today.
    #[must_use]
    pub fn counts(date: &str) -> String {
        let Some(dates) = Dates::of(date) else {
            return String::new();
        };
        // A month stays readable all through the next one, and a day through
        // the one after it.
        let [months, days] = [
            ([&dates.month, &dates.last_month], 100 * 86_400),
            ([&dates.day, &dates.yesterday], 3 * 86_400),
        ]
        .map(|(names, seconds)| {
            names
                .map(|name| format!("pings:{name}={seconds}"))
                .join(",")
        });
        format!("{months},{days} {}", dates.adds())
    }

    /// The counts a ping is added to: the month's and the day's.
    pub(crate) fn adds(&self) -> String {
        format!("pings:{},pings:{}", self.month, self.day)
    }
}

#[cfg(test)]
mod tests;
