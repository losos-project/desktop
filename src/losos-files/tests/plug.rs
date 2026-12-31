//! What the machine is given, and what it answers.

use losos_files::{Blocks, Drive, Listed, Plug};
use losos_vm::Disk;
use std::path::Path;

/// The drives of `lsblk.json`.
struct Drives;

impl Drives {
    fn drive(device: &str) -> Drive {
        let blocks = Blocks::read(include_bytes!("lsblk.json")).unwrap();
        let mut drives = blocks.drives(Path::new("/nonexistent")).into_iter();
        drives.find(|drive| drive.device() == device).unwrap()
    }

    fn disk(device: &str) -> Disk {
        Plug::with_serial(&Self::drive(device), "S1").disk()
    }
}

#[test]
fn a_made_up_serial_is_one_that_qemu_takes() {
    let drive = Drives::drive("sda1");
    let serials = [0, 1].map(|_| Plug::new(&drive).unwrap().serial().to_owned());
    assert_ne!(serials[0], serials[1]);
    for serial in serials {
        assert_eq!(serial.len(), 20, "{serial}");
        assert!(serial.chars().all(|c| c.is_ascii_hexdigit()), "{serial}");
    }
}

#[test]
fn a_partition_is_given_alone_and_with_its_sectors() {
    let expected = Disk::new(Path::new("/dev/sda1"), "S1").sectors((512, 4096));
    assert_eq!(Drives::disk("sda1"), expected);
}

#[test]
fn a_disc_is_only_read() {
    let writable = Drives::disk("sr0").read_only(false);
    assert_ne!(Drives::disk("sr0"), writable);
}

#[test]
fn reads_the_machines_list() {
    let listed =
        Listed::read("STICK\tvfat\t8\tsda1\tA1\n\tntfs\t9\tsdb\tB2\nShare\tcifs\t0\tshare:x\n");
    assert_eq!(listed.len(), 2, "a line of an older machine has no serial");
    assert_eq!(listed[0], Listed::read("STICK\tvfat\t8\tsda1\tA1")[0]);
    assert_ne!(listed[1], Listed::read("X\tntfs\t9\tsdb\tB2")[0]);
}

#[test]
fn an_encrypted_stick_is_offered_until_it_is_unlocked() {
    let list =
        "\tcrypto_LUKS\t16000000000\tsda1\tA1\n\tntfs\t9\tsdb\tB2\nMine\text4\t8\tdm-0\tA1\n";
    let listed = Listed::read(list);
    let is_locked: Vec<bool> = listed.iter().map(Listed::is_locked).collect();
    assert_eq!(is_locked, [true, false, false]);
    let is_unlocked: Vec<bool> = listed.iter().map(Listed::is_unlocked).collect();
    assert_eq!(is_unlocked, [false, false, true]);
    assert_eq!(
        listed[0].drive().to_string(),
        "stick-sda1\t16 GB drive\tcrypto_LUKS\t16000000000"
    );
}
