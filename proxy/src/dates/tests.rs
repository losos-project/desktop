use super::Dates;
use crate::region::Region;

#[test]
fn every_count_a_ping_touches_is_kept() {
    let counts = Dates::counts("2027-01-01");
    let (kept, shown) = counts.split_once(' ').expect("two lists");
    let keys: Vec<&str> = kept
        .split(',')
        .filter_map(|pair| Some(pair.split_once('=')?.0))
        .collect();
    let dates = Dates::of("2027-01-01").expect("a date");
    for list in [dates.adds(Region::Eu), dates.reads()] {
        assert!(list.split(',').all(|key| keys.contains(&key)), "{list}");
    }
    assert_eq!(keys.len(), 10);
    assert!(kept.contains("actives:2026-12=8640000,"), "{kept}");
    assert!(kept.contains("actives:2026-12-31=259200,"), "{kept}");
    assert_eq!(shown, "actives:2027-01,actives:2027-01-01");
}

#[test]
fn what_is_no_date_has_no_counts() {
    for date in ["", "2027-13-01", "2027-01"] {
        assert_eq!(Dates::counts(date), "", "{date}");
    }
}
