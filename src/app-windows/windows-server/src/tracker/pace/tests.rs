use std::time::{Duration, Instant};

use super::Pace;

/// How often the list is read in `ticks` of 100 ms from `start`.
fn readings(pace: &mut Pace, start: Instant, ticks: u32, watched: bool) -> usize {
    (0..ticks)
        .filter(|tick| pace.is_due(watched, start + Duration::from_millis(100) * *tick))
        .count()
}

#[test]
fn reads_every_time_while_someone_watches() {
    assert_eq!(
        readings(&mut Pace::default(), Instant::now(), 100, true),
        100
    );
}

#[test]
fn reads_every_two_seconds_while_nobody_watches() {
    assert_eq!(
        readings(&mut Pace::default(), Instant::now(), 100, false),
        5
    );
}

#[test]
fn reads_at_once_when_someone_starts_or_stops_watching() {
    let (mut pace, now) = (Pace::default(), Instant::now());
    let tick = Duration::from_millis(100);
    assert!(pace.is_due(false, now));
    assert!(!pace.is_due(false, now + tick));
    assert!(pace.is_due(true, now + tick * 2));
    assert!(pace.is_due(false, now + tick * 3));
    assert!(!pace.is_due(false, now + tick * 4));
}
