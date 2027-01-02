use super::*;

#[test]
fn only_what_wakes_in_a_moment_sleeps_sooner() {
    let minutes = |way, focused| Watch::patience(way, focused).as_secs() / 60;
    assert_eq!(minutes(Way::Freeze, true), 1);
    assert_eq!(minutes(Way::Freeze, false), 5);
    assert_eq!(minutes(Way::Stop, true), 5);
}
