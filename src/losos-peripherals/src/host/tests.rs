use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;

use super::usb_machine::controllers;
use super::Config;
use crate::route::Route;
use crate::splice::splice;

#[test]
fn controllers_come_from_hostdev_definitions() {
    let dir = std::env::temp_dir().join(format!("losos-hostdevs-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("0000:00:14.0.xml"),
        "<hostdev mode='subsystem' type='pci' managed='yes'><source>\
         <address domain='0x0000' bus='0x00' slot='0x14' function='0x0'/></source></hostdev>",
    )
    .unwrap();
    assert_eq!(
        controllers(&dir).into_iter().collect::<Vec<_>>(),
        ["0000:00:14.0"]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn routes_name_their_disposable_machines() {
    let config: Config = serde_json::from_str(
        r#"{
            "network": {"name": "sys-net", "cid": 4100, "unit": "n"},
            "storage": {"name": "sys-files", "cid": 4101, "unit": "f"},
            "bluetooth": {"name": "sys-bluetooth", "cid": 4111, "unit": "b"},
            "disposable": "/busybox.xml",
            "disposables": {
                "audio": {
                    "template": "/sound.xml",
                    "bridges": [{"dir": "/run/losos-peripherals/sound", "port": 3244}]
                }
            },
            "disposable_cids": [4120, 4199],
            "state": "/var/lib/losos-peripherals",
            "control": "/run/losos-peripherals/control"
        }"#,
    )
    .unwrap();
    let sound = &config.disposables[&Route::Audio];
    assert_eq!(sound.template, Path::new("/sound.xml"));
    assert_eq!(sound.bridges[0].port, 3244);
    assert!(!config.disposables.contains_key(&Route::Camera));
}

#[test]
fn a_bridge_joins_its_socket_to_the_other_end() {
    let dir = std::env::temp_dir().join(format!("losos-splice-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("server");
    let server = UnixListener::bind(&path).unwrap();
    let echo = thread::spawn(move || {
        let (conn, _) = server.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&conn).read_line(&mut line).unwrap();
        (&conn).write_all(line.to_uppercase().as_bytes()).unwrap();
    });
    let (near, far) = UnixStream::pair().unwrap();
    let server = UnixStream::connect(&path).unwrap();
    let joined = thread::spawn(move || splice(&far, &server));
    (&near).write_all(b"hello\n").unwrap();
    let mut answer = String::new();
    BufReader::new(&near).read_line(&mut answer).unwrap();
    assert_eq!(answer, "HELLO\n");
    echo.join().unwrap();
    joined.join().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}
