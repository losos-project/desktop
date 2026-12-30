//! Calls that change nothing, on the machine the tests run on.
#![cfg(windows)]

use std::io::ErrorKind;
use std::path::Path;

use losos_windows_calls::{
    Administrator, GUID, LocalMachine, Partition, PhysicalDrive, System, Volume,
};

#[test]
fn the_machine_says_what_it_is() {
    assert!(System::processor().is_some());
    assert!(System::memory().unwrap() > 0);
    // C: is the third letter.
    assert_ne!(System::drive_letters() & 0b100, 0);
    assert!(Volume::free_space(Path::new(r"C:\")).unwrap() > 0);
    // Both answers are right ones; the calls must only come back.
    let _ = (System::is_uefi(), Administrator::is_current());
}

#[test]
fn what_is_not_there_is_an_error_and_not_a_value() {
    let missing = PhysicalDrive::open(u32::MAX).unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    assert!(Volume::open("no such drive").is_err());
    assert!(Volume::free_space(Path::new(r"C:\no such directory")).is_err());
    assert_eq!(
        LocalMachine::dword(r"SOFTWARE\no such key", "no value"),
        None
    );
}

#[test]
fn a_new_partition_keeps_what_it_was_made_with() {
    let kind = GUID::from_u128(0xebd0a0a2_b9e5_4433_87c0_68b6b72699c7);
    let id = GUID::from_u128(7);
    let partition = Partition::at(1 << 20..u64::MAX, kind, id)
        .with_attributes(1)
        .with_label(&"a".repeat(37));
    assert_eq!(partition.start(), 1 << 20);
    assert_eq!(partition.size(), u64::MAX - (1 << 20));
    assert_eq!(partition.number(), 0);
    let fields = |g: GUID| (g.data1, g.data2, g.data3, g.data4);
    assert_eq!(fields(partition.kind()), fields(kind));
    assert_eq!(fields(partition.id()), fields(id));
}
