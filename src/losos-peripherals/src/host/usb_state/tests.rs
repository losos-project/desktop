use std::fs;
use std::time::{Duration, Instant};

use super::UsbState;
use crate::host::UsbMachine;

/// A machine given one controller, in a list of its own.
fn given(name: &str, stays: bool, list: &str) -> UsbState {
    let path = std::env::temp_dir().join(format!("losos-usb-{name}-{}", std::process::id()));
    fs::write(&path, list).unwrap();
    let machine: UsbMachine = serde_json::from_value(serde_json::json!({
        "name": name, "cid": 4110, "unit": "u", "devices": path, "stays": stays,
    }))
    .unwrap();
    let state = UsbState::of(&[machine]).remove(&4110).unwrap();
    fs::remove_file(&path).unwrap();
    state
}

fn ago(seconds: u64) -> Option<Instant> {
    Instant::now().checked_sub(Duration::from_secs(seconds))
}

#[test]
fn controllers_come_from_the_passthrough_units_list() {
    let usb = given("list", false, "0000:00:14.0\n0000:05:00.3\n");
    assert!(usb.holds("0000:00:14.0") && usb.holds("0000:05:00.3"));
    assert!(!usb.holds("0000:00:15.0"));
    assert!(!given("none", false, "").has_controllers());
}

#[test]
fn one_stops_after_a_minute_of_nothing() {
    let mut usb = given("lazy", false, "0000:00:14.0\n");
    assert_eq!(usb.start().as_deref(), Some("u"));
    assert_eq!(usb.start(), None);
    usb.came();
    assert_eq!(usb.stop_if_idle(false), None);
    usb.idle = ago(61);
    assert_eq!(usb.stop_if_idle(true), None);
    assert_eq!(usb.stop_if_idle(false), None, "the minute starts over");
    usb.idle = ago(61);
    assert_eq!(usb.stop_if_idle(false).as_deref(), Some("u"));
    usb.went();
    assert_eq!(usb.start_again(), None);
}

#[test]
fn the_other_stays_and_comes_back() {
    let mut usb = given("stays", true, "0000:00:14.0\n");
    usb.came();
    usb.idle = ago(3600);
    assert_eq!(usb.stop_if_idle(false), None);
    assert_eq!(usb.start_again(), None);
    usb.went();
    assert_eq!(usb.start_again().as_deref(), Some("u"));
    assert_eq!(usb.start_again(), None, "it is starting");
    usb.starting = ago(31);
    assert_eq!(usb.start_again().as_deref(), Some("u"));
}

#[test]
fn with_no_controller_it_never_runs() {
    let mut usb = given("unused", true, "");
    assert!(!usb.has_taken());
    assert_eq!(usb.start_again(), None);
}
