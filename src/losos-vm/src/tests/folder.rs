//! Folders plugged into a machine that runs.

use std::path::Path;

use serde_json::{Value, json};

use super::{Qemu, done, refused};
use crate::{Error, Folder, Monitor};

fn home() -> Folder<'static> {
    Folder::new("home", Path::new("/run/home.sock"))
}

/// The devices in the machine, as QEMU lists them.
fn devices(names: &[&str]) -> Vec<Value> {
    let all: Vec<Value> = names.iter().map(|name| json!({ "name": name })).collect();
    vec![json!({ "return": all })]
}

fn no_chardev() -> Vec<Value> {
    refused("GenericError", "Chardev 'folder-home' not found")
}

#[test]
fn a_folder_goes_in_once_its_virtiofsd_is_reached() {
    let answers = vec![devices(&["free0"]), no_chardev(), done(), done()];
    let qemu = Qemu::that_says("folder", answers);
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    monitor.plug_folder(home()).expect("a free port");
    drop(monitor);
    let expected = "qom-list chardev-remove chardev-add device_add";
    assert_eq!(qemu.commands().join(" "), expected);
}

#[test]
fn a_folder_that_is_in_is_left_alone() {
    let qemu = Qemu::that_says("folder-in", vec![devices(&["free0", "home"])]);
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    monitor.plug_folder(home()).expect("nothing to do");
    drop(monitor);
    assert_eq!(qemu.commands(), ["qom-list"]);
}

#[test]
fn a_folder_that_cannot_go_in_leaves_no_connection() {
    let full = refused("GenericError", "the machine is not ready");
    let answers = vec![devices(&[]), no_chardev(), done(), full, done()];
    let qemu = Qemu::that_says("folder-not", answers);
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    let plugged = monitor.plug_folder(home());
    assert!(matches!(plugged, Err(Error::Refused { .. })), "{plugged:?}");
    drop(monitor);
    let expected = "qom-list chardev-remove chardev-add device_add chardev-remove";
    assert_eq!(qemu.commands().join(" "), expected);
}
