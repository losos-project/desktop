//! Turning a machine off by its power button.

use std::time::Duration;

use serde_json::json;

use super::{Qemu, done};
use crate::Monitor;

#[test]
fn powered_down_is_when_qemu_has_ended() {
    let off = json!({ "event": "SHUTDOWN", "data": { "guest": true } });
    let qemu = Qemu::that_says("off", vec![vec![json!({ "return": {} }), off]]);
    let monitor = Monitor::at(&qemu.socket).expect("it answers");
    assert!(
        monitor
            .power_down(Duration::from_secs(10))
            .expect("no refusal")
    );
}

#[test]
fn a_machine_that_missed_the_power_button_is_asked_again() {
    let off = json!({ "event": "SHUTDOWN", "data": { "guest": true } });
    let heard = vec![json!({ "return": {} }), off];
    let qemu = Qemu::that_says("missed", vec![done(), heard]);
    let monitor = Monitor::at(&qemu.socket).expect("it answers");
    let off = monitor.power_down(Duration::from_secs(5));
    assert!(off.expect("no refusal"));
    assert_eq!(qemu.commands(), ["system_powerdown", "system_powerdown"]);
}
