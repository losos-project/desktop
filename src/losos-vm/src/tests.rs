//! Against a monitor that answers as QEMU does.

use std::{
    io::{BufRead, BufReader, Write},
    os::{
        fd::AsFd,
        unix::net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{Card, Disk, Error, Image, Monitor};

/// A stand-in for QEMU: what it answers each command with, in order, and the
/// commands it was given once it is done.
struct Qemu {
    socket: PathBuf,
    given: JoinHandle<Vec<Value>>,
}

impl Qemu {
    fn that_says(test: &str, answers: Vec<Vec<Value>>) -> Qemu {
        let socket = std::env::temp_dir().join(format!("losos-vm-{test}-{}", std::process::id()));
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("a socket");
        let given = thread::spawn(move || {
            let (mut to, _) = listener.accept().expect("a caller");
            let mut lines = BufReader::new(to.try_clone().expect("a copy")).lines();
            Qemu::say(&mut to, &json!({ "QMP": { "version": {} } }));
            lines.next();
            Qemu::say(&mut to, &json!({ "return": {} }));
            let mut given = Vec::new();
            for answer in answers {
                let Some(Ok(line)) = lines.next() else { break };
                given.push(serde_json::from_str(&line).expect("JSON"));
                for said in &answer {
                    Qemu::say(&mut to, said);
                }
            }
            given
        });
        Qemu { socket, given }
    }

    fn say(to: &mut UnixStream, said: &Value) {
        writeln!(to, "{said}").expect("a caller that listens");
    }

    fn commands(self) -> Vec<String> {
        let _ = std::fs::remove_file(&self.socket);
        let given = self.given.join().expect("no panic");
        given
            .iter()
            .map(|command| command["execute"].as_str().unwrap_or_default().to_owned())
            .collect()
    }
}

fn done() -> Vec<Value> {
    vec![json!({ "return": {} })]
}

fn refused(class: &str, description: &str) -> Vec<Value> {
    vec![json!({ "error": { "class": class, "desc": description } })]
}

fn missing() -> Vec<Value> {
    refused("DeviceNotFound", "Device 'vnet-tor' not found")
}

fn port() -> &'static str {
    "vnet-tor"
}

fn card() -> Card<'static> {
    Card::new(port(), "52:54:00:4c:1e:03")
}

#[test]
fn a_card_goes_into_the_first_free_port() {
    let taken = "PCI: slot 0 function 0 already occupied by virtio-net-pci";
    let qemu = Qemu::that_says(
        "card",
        vec![
            vec![json!({ "return": [{ "name": "card0", "type": "child" }] })],
            missing(),
            done(),
            refused("GenericError", taken),
            vec![
                json!({ "event": "NIC_RX_FILTER_CHANGED" }),
                json!({ "return": {} }),
            ],
        ],
    );
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    monitor.plug_card(card()).expect("a free port");
    drop(monitor);
    let expected = "qom-list netdev_del netdev_add device_add device_add";
    assert_eq!(qemu.commands().join(" "), expected);
}

#[test]
fn a_card_whose_plugging_was_cut_short_goes_in() {
    let none = vec![json!({ "return": [] })];
    let qemu = Qemu::that_says("short", vec![none, done(), done(), done()]);
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    monitor.plug_card(card()).expect("a free port");
}

#[test]
fn a_card_that_is_in_is_left_alone() {
    let qemu = Qemu::that_says(
        "again",
        vec![vec![
            json!({ "return": [{ "name": port(), "type": "child" }] }),
        ]],
    );
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    monitor.plug_card(card()).expect("nothing to do");
    drop(monitor);
    assert_eq!(qemu.commands(), ["qom-list"]);
}

#[test]
fn a_card_is_out_once_the_machine_lets_go() {
    let gone = json!({ "event": "DEVICE_DELETED", "data": { "device": port() } });
    let qemu = Qemu::that_says("out", vec![vec![json!({ "return": {} }), gone], done()]);
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    monitor.unplug_card(port()).expect("it lets go");
    drop(monitor);
    assert_eq!(qemu.commands(), ["device_del", "netdev_del"]);
}

#[test]
fn a_card_that_is_gone_is_out() {
    let qemu = Qemu::that_says("gone", vec![missing(), missing()]);
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    monitor.unplug_card(port()).expect("nothing to do");
}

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
fn a_name_stays_in_the_folder() {
    for name in ["", "../sys-net", "a/b", "."] {
        assert!(matches!(Monitor::of(name), Err(Error::Name(_))), "{name}");
    }
}

#[test]
fn a_disk_is_closed_once_its_device_is_out() {
    let gone = json!({ "event": "DEVICE_DELETED", "data": { "device": "disk-sda1" } });
    let busy = refused("GenericError", "Node disk-sda1 is in use");
    let out = vec![json!({ "return": {} }), gone];
    let qemu = Qemu::that_says("disk", vec![out, busy, done()]);
    let mut monitor = Monitor::at(&qemu.socket).expect("it answers");
    let disk = Disk::new(Path::new("/dev/sda1"), "S1");
    monitor.unplug_disk(&disk).expect("it lets go");
    drop(monitor);
    let expected = ["device_del", "blockdev-del", "blockdev-del"];
    assert_eq!(qemu.commands(), expected);
}

#[test]
fn an_image_that_cannot_be_plugged_in_is_let_go_of() {
    let set = vec![json!({ "return": { "fdset-id": 3, "fd": 9 } })];
    let full = refused("GenericError", "no free USB port");
    let qemu = Qemu::that_says("image", vec![set, done(), full, done(), done()]);
    let mut monitor = Monitor::at(&qemu.socket).expect("a monitor");
    let file = std::fs::File::open("Cargo.toml").expect("a file");
    let plugged = monitor.insert_image(&Image::new("S1"), file.as_fd());
    assert!(matches!(plugged, Err(Error::Refused { .. })), "{plugged:?}");
    drop(monitor);
    assert_eq!(
        qemu.commands(),
        [
            "add-fd",
            "blockdev-add",
            "device_add",
            "blockdev-del",
            "remove-fd"
        ]
    );
}
