use super::Dates;

#[test]
fn every_count_a_ping_touches_is_kept() {
    let counts = Dates::counts("2027-01-01");
    let (kept, shown) = counts.split_once(' ').expect("two lists");
    assert_eq!(
        kept,
        "pings:2027-01=8640000,pings:2026-12=8640000,\
         pings:2027-01-01=259200,pings:2026-12-31=259200"
    );
    assert_eq!(shown, "pings:2027-01,pings:2027-01-01");
}

#[test]
fn the_day_before_follows_the_calendar() {
    for (date, before) in [
        ("2028-03-01", "2028-02-29"),
        ("2100-03-01", "2100-02-28"),
        ("2026-05-01", "2026-04-30"),
        ("2026-05-02", "2026-05-01"),
    ] {
        let counts = Dates::counts(date);
        assert!(
            counts.contains(&format!("pings:{before}=259200 ")),
            "{counts}"
        );
    }
}

#[test]
fn what_is_no_date_has_no_counts() {
    for date in ["", "2027-13-01", "2027-02-30", "2027-01"] {
        assert_eq!(Dates::counts(date), "", "{date}");
    }
}
