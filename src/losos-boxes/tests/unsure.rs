//! When an instance that could not be told apart is asked about again.

use std::time::{Duration, Instant};

use losos_boxes::{Instance, Unsure, BOX_TYPE, DOMAIN};

fn instance(name: &str) -> Instance {
    Instance {
        name: name.to_owned(),
        service_type: BOX_TYPE.to_owned(),
        domain: DOMAIN.to_owned(),
        ifindex: 2,
        family: 2,
    }
}

#[test]
fn asks_again_later_and_later_and_then_no_more() {
    let (mut unsure, start) = (Unsure::default(), Instant::now());
    assert_eq!(unsure.due(), None);
    unsure.ask_again(instance("box"), start);
    let mut waited = Vec::new();
    let mut now = start;
    while let Some(due) = unsure.due() {
        assert_eq!(unsure.next(now), None, "asked about too early");
        waited.push((due - now).as_secs());
        now = due;
        assert_eq!(unsure.next(now), Some(instance("box")));
        assert_eq!(unsure.next(now), None, "asked about twice");
        unsure.ask_again(instance("box"), now);
    }
    assert_eq!(waited, [2, 4, 8, 16, 32, 64, 128]);
}

#[test]
fn one_that_is_known_or_gone_is_not_asked_about() {
    let (mut unsure, start) = (Unsure::default(), Instant::now());
    unsure.ask_again(instance("box"), start);
    unsure.ask_again(instance("printer"), start);
    unsure.forget(&instance("box"));
    let later = start + Duration::from_secs(5);
    assert_eq!(unsure.next(later), Some(instance("printer")));
    assert_eq!(unsure.next(later), None);
    unsure.forget(&instance("printer"));
    assert_eq!(unsure.due(), None);
}
