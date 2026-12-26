//! Which disks an install takes, and which it refuses before any is erased.
use std::fs;
use std::path::Path;

use losos_installer::choice::Choice;
use losos_installer::disks::{self, Disk};
use losos_installer::smallest::Smallest;

fn disk(name: &str, size: u64) -> Disk {
    Disk {
        name: name.into(),
        path: Path::new("/dev").join(name),
        size,
        model: String::new(),
        removable: false,
        rotational: false,
        seq: 1,
    }
}

#[test]
fn a_disk_too_small_for_a_partition_is_refused() {
    let with = |size| {
        let disks = vec![disk("sda", 64 << 30), disk("sdb", size)];
        Choice::fit(disks, Smallest::default()).map(|c| c.more.len())
    };
    assert_eq!(
        with(10 << 20).unwrap_err(),
        "sdb, 0.0 GB is too small to be of use. Leave it out."
    );
    assert_eq!(with(100_000_000), Ok(1));
}

#[test]
fn a_name_that_went_to_another_disk_is_noticed() {
    let listed = [disk("sda", 1 << 30), disk("sdb", 1 << 30)];
    let other = Disk {
        seq: 9,
        ..listed[1].clone()
    };
    assert!(other.replaces_one_of(&listed));
    assert!(!listed[1].replaces_one_of(&listed));
    // Nothing is refused where no list was asked for.
    assert!(!other.replaces_one_of(&[]));

    // And once more before the first is erased.
    let sys = std::env::temp_dir().join(format!("losos-changed-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sys);
    for disk in &listed {
        let dir = sys.join("class/block").join(&disk.name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("diskseq"), "1\n").unwrap();
    }
    let picked = Choice::fit(listed.to_vec(), Smallest::default()).unwrap();
    assert_eq!(picked.unchanged(&sys), Ok(()));
    fs::write(sys.join("class/block/sdb/diskseq"), "9\n").unwrap();
    assert!(picked.unchanged(&sys).unwrap_err().starts_with("/dev/sdb "));
    fs::remove_dir_all(&sys).unwrap();
}

#[test]
fn a_disk_on_a_cable_counts_as_removable() {
    let sys = std::env::temp_dir().join(format!("losos-cable-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sys);
    let write = |path: &str, text: &str| {
        let path = sys.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    for (name, kind) in [("mmcblk0", "MMC\n"), ("mmcblk1", "SD\n")] {
        write(&format!("block/{name}/size"), "125829120\n");
        write(&format!("block/{name}/device/type"), kind);
    }
    // The kernel's own link from /sys/block to the device a disk is on.
    let usb = "devices/pci0000:00/0000:00:14.0/usb2/2-1/host0/block/sda";
    write(&format!("{usb}/size"), "2000409264\n");
    write(&format!("{usb}/removable"), "0\n");
    std::os::unix::fs::symlink(sys.join(usb), sys.join("block/sda")).unwrap();

    let found = disks::list(&sys, None);
    fs::remove_dir_all(&sys).unwrap();
    let removable: Vec<(&str, bool)> = found
        .iter()
        .map(|d| (d.name.as_str(), d.removable))
        .collect();
    assert_eq!(
        removable,
        [("mmcblk0", false), ("mmcblk1", true), ("sda", true)]
    );
}
