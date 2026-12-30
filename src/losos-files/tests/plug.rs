//! What the machine is given, and what it answers.

use losos_files::{Blocks, Listed, Plug};
use std::path::Path;

/// The drives of `lsblk.json`.
struct Drives;

impl Drives {
    fn plug(device: &str, number: u64) -> Plug {
        let blocks = Blocks::read(include_bytes!("lsblk.json")).unwrap();
        let drives = blocks.drives(Path::new("/nonexistent"));
        let drive = drives.iter().find(|d| d.device() == device).unwrap();
        Plug::with_serial(drive, number, "S1")
    }
}

#[test]
fn a_partition_is_given_alone_and_with_its_sectors() {
    let xml = Drives::plug("sda1", 0x801).xml();
    assert!(xml.contains("<source dev='/dev/sda1'/>"), "{xml}");
    assert!(xml.contains("logical_block_size='512' physical_block_size='4096'"));
    assert!(xml.contains("<serial>S1</serial></disk>"), "{xml}");
}

#[test]
fn a_disc_is_only_read() {
    assert!(Drives::plug("sr0", 0xb00).xml().contains("<readonly/>"));
}

#[test]
fn two_drives_never_share_a_name_in_the_machine() {
    let target = |number| {
        let xml = Drives::plug("sdb", number).xml();
        let after = xml.split("<target dev='").nth(1).unwrap();
        after.split('\'').next().unwrap().to_owned()
    };
    assert_eq!(target(0), "sda");
    assert_eq!(target(25), "sdz");
    assert_eq!(target(26), "sdaa");
    assert_eq!(target(701), "sdzz");
    assert_eq!(target(702), "sdaaa");
}

#[test]
fn reads_the_machines_list() {
    let listed =
        Listed::read("STICK\tvfat\t8\tsda1\tA1\n\tntfs\t9\tsdb\tB2\nShare\tcifs\t0\tshare:x\n");
    assert_eq!(listed.len(), 2, "a line of an older machine has no serial");
    assert_eq!(listed[0], Listed::read("STICK\tvfat\t8\tsda1\tA1")[0]);
    assert_ne!(listed[1], Listed::read("X\tntfs\t9\tsdb\tB2")[0]);
}
