//! The list of volumes, as the host reads it.

use losos_filesd::{Volume, VolumeList};

/// The volumes on a drive.
struct Stick;

impl Stick {
    fn volume(device: &str) -> Volume {
        Volume {
            device: device.into(),
            label: "STICK".into(),
            uuid: "1234-ABCD".into(),
            fstype: "vfat".into(),
        }
    }
}

#[test]
fn keeps_the_volume_list() {
    let mut list = VolumeList::default();
    list.add("STICK", &Stick::volume("sda1"), 8_000_000, "A1");
    list.add("Photos", &Stick::volume("sda2"), 1, "");
    assert_eq!(list.names().collect::<Vec<_>>(), ["STICK", "Photos"]);
    assert_eq!(list.device_of("Photos"), Some("sda2"));
    assert_eq!(list.device_of("nope"), None);
    assert_eq!(list.on("sda2"), Some(("vfat", Some("Photos"))));
    assert_eq!(list.on("sdb"), None);
    assert_eq!(VolumeList::read(list.text().to_owned()), list);
}

#[test]
fn one_that_could_not_be_mounted_has_no_name() {
    let mut list = VolumeList::default();
    list.add("", &Stick::volume("sdb"), 1, "B2");
    assert_eq!(list.text(), "\tvfat\t1\tsdb\tB2\n");
    assert_eq!(list.names().count(), 0);
    assert_eq!(list.on("sdb"), Some(("vfat", None)));
}

#[test]
fn a_serial_adds_no_line_and_no_field() {
    let mut list = VolumeList::default();
    list.add("STICK", &Stick::volume("sda1"), 1, "A\t1\nFAKE");
    assert_eq!(list.text(), "STICK\tvfat\t1\tsda1\tA1FAKE\n");
}
