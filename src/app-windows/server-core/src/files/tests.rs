//! Tests of receiving files.

use std::fs;
use std::path::PathBuf;

use app_windows_protocol::{FileData, FileStart};

use super::{file_name, numbered, Incoming};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("app-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn start(incoming: &mut Incoming, file: u32, name: &str, size: u64) {
    incoming
        .start(&FileStart {
            file,
            name: name.into(),
            size,
            open: false,
        })
        .unwrap();
}

#[test]
fn saves_pieces_under_a_free_name() {
    let dir = folder("pieces");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Tool.dmg"), b"older").unwrap();
    let mut incoming = Incoming::new(dir.clone(), |_| Ok(()));
    start(&mut incoming, 1, "../../Tool.dmg", 6);
    for piece in [&b"abc"[..], b"def"] {
        incoming
            .data(&FileData {
                file: 1,
                data: piece.to_vec(),
            })
            .unwrap();
    }
    let (saved, failed) = incoming.end(1).unwrap();
    assert_eq!(saved.path, dir.join("Tool (2).dmg").to_string_lossy());
    assert!(!saved.opened && failed.is_none());
    assert_eq!(fs::read(dir.join("Tool (2).dmg")).unwrap(), b"abcdef");
    assert_eq!(fs::read(dir.join("Tool.dmg")).unwrap(), b"older");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn removes_what_never_finished() {
    let dir = folder("unfinished");
    let mut incoming = Incoming::new(dir.clone(), |_| Ok(()));
    start(&mut incoming, 1, "short.pkg", 10);
    start(&mut incoming, 2, "long.pkg", 1);
    incoming
        .data(&FileData {
            file: 1,
            data: b"abc".to_vec(),
        })
        .unwrap();
    assert!(incoming.end(1).is_err());
    assert!(!dir.join("short.pkg").exists());
    assert!(incoming
        .data(&FileData {
            file: 2,
            data: b"too much".to_vec(),
        })
        .is_err());
    assert!(!dir.join("long.pkg").exists());
    start(&mut incoming, 3, "gone.dmg", 5);
    drop(incoming);
    assert!(!dir.join("gone.dmg").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn names_stay_in_the_folder() {
    assert_eq!(file_name("a/b/.hidden.dmg").unwrap(), "hidden.dmg");
    assert!(file_name("..").is_err());
    assert!(file_name("/").is_err());
    assert_eq!(numbered("archive", 3), "archive (3)");
    assert_eq!(numbered(".dmg", 2), ".dmg (2)");
}

#[test]
fn names_carry_no_drive_stream_or_device() {
    // The dot that hid the name goes first, then what a drive would read.
    assert_eq!(file_name(".C:example.txt").unwrap(), "C_example.txt");
    assert_eq!(file_name("a:b").unwrap(), "a_b");
    assert_eq!(file_name("NUL.txt").unwrap(), "_NUL.txt");
    assert_eq!(file_name("com1").unwrap(), "_com1");
    assert_eq!(file_name("com10").unwrap(), "com10");
    assert_eq!(file_name("name. ").unwrap(), "name");
}
