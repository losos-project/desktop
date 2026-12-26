//! The disks a system finds, and what it does with them.
mod pc;

use std::fs;
use std::path::{Path, PathBuf};

use losos_home_disks::{Blocks, Home, Layout, Mounts};
use pc::{ESP, Sys, TAG, USR};

#[test]
fn the_disk_under_a_partition_and_a_mapping() {
    let sys = Sys::pc("under");
    let blocks = sys.blocks();
    let under = |node: &str| blocks.disk_of(Path::new(node));
    assert_eq!(under("/dev/nvme0n1p1").as_deref(), Some("nvme0n1"));
    assert_eq!(under("/dev/sda").as_deref(), Some("sda"));
    assert_eq!(under("/dev/dm-0").as_deref(), Some("nvme0n1"));
    assert_eq!(under("/dev/nowhere"), None);
}

#[test]
fn only_this_systems_disks_are_joined() {
    let sys = Sys::pc("joined");
    let names = |disk| -> Vec<String> {
        let joined = sys.blocks().joined(disk);
        joined.into_iter().map(|p| p.name).collect()
    };
    assert_eq!(Blocks::tag(ESP).as_deref(), Some(TAG));
    assert!(TAG.len() <= 36);
    assert_eq!(names("nvme0n1"), ["sda1", "sdb1"]);
    assert_eq!(names("sdc"), [""; 0]);
}

#[test]
fn repart_is_told_only_when_there_are_more_disks() {
    let sys = Sys::pc("layout");
    let (blocks, out) = (sys.blocks(), sys.0.join("repart.d"));
    let layout = |disk| Layout {
        blocks: &blocks,
        disk,
    };
    let write = |disk| {
        let others = layout(disk).others().unwrap();
        layout(disk).write(&others, &out).unwrap();
        others
    };
    assert_eq!(write("sdc"), [""; 0]);
    assert!(!out.exists());

    assert_eq!(write("nvme0n1"), ["sda", "sdb"]);
    let read = |file: &str| fs::read_to_string(out.join(file)).unwrap();
    assert_eq!(
        read("40-home.conf.d/losos-home-disks.conf"),
        "[Partition]\nLabel=losos-home+2\nFormat=btrfs\nWeight=750\n"
    );
    assert_eq!(
        read("30-root.conf.d/losos-home-disks.conf"),
        "[Partition]\nWeight=500\n"
    );
    assert_eq!(Layout::planned(&out), 2);
    assert_eq!(Layout::planned(&sys.0), 0);
}

#[test]
fn a_disk_nobody_installed_onto_is_not_taken() {
    let sys = Sys::pc("stranger");
    let blocks = sys.blocks();
    let (blocks, disk) = (&blocks, "nvme0n1");
    let others = || Layout { blocks, disk }.others();
    // Tied to a /usr, whose UUID is the same on every PC.
    sys.device("sdd", 50 << 30);
    sys.partition("sdd/sdd1", &Blocks::tag(USR).unwrap(), "6-7");
    assert_eq!(others().unwrap(), ["sda", "sdb"]);
    // Tied to the ESP, as one disk more than /home's label counts.
    sys.device("sde", 50 << 30);
    sys.partition("sde/sde1", TAG, "77777777-aaaa-bbbb-cccc-1");
    assert!(others().is_err());
    // A /home on one disk counts none.
    let home = sys.0.join("devices/nvme0n1/nvme0n1p7/uevent");
    fs::write(&home, "PARTNAME=home\nPARTUUID=2-3\n").unwrap();
    assert!(others().is_err());
    // Without a /home there is no count: a reset may have been cut short.
    fs::write(&home, "PARTNAME=losos-swap\nPARTUUID=2-3\n").unwrap();
    assert_eq!(others().unwrap(), ["sda", "sdb", "sde"]);
}

#[test]
fn home_misses_the_disks_it_does_not_have() {
    let sys = Sys::pc("home");
    let blocks = sys.blocks();
    let home = Home::new(&blocks, &sys.0);
    assert!(home.missing("nvme0n1", 2).is_err());
    assert_eq!(home.missing("nvme0n1", 0), Ok(Vec::new()));
    assert_eq!(home.missing("sdc", 2), Ok(Vec::new()));

    let devices = sys.0.join("fs/btrfs/789f24fd/devices");
    fs::create_dir_all(devices.join("nvme0n1p7")).unwrap();
    fs::create_dir_all(devices.join("sda1")).unwrap();
    assert_eq!(
        home.missing("nvme0n1", 2),
        Ok(vec![PathBuf::from("/dev/sdb1")])
    );
    // It has as many as it was made for, whatever else claims to be one.
    assert_eq!(home.missing("nvme0n1", 1), Ok(Vec::new()));
    sys.device("sde", 50 << 30);
    sys.partition("sde/sde1", TAG, "77777777-aaaa-bbbb-cccc-1");
    assert!(home.missing("nvme0n1", 2).is_err());
}

#[test]
fn the_device_of_a_mount() {
    let mounts = Mounts(
        "21 1 259:7 / / rw - ext4 /dev/nvme0n1p6 rw\n\
         22 21 254:0 / /usr ro,relatime shared:1 - erofs /dev/mapper/usr ro\n",
    );
    assert_eq!(mounts.source("/usr"), Some("/dev/mapper/usr".into()));
    assert_eq!(mounts.source("/home"), None);
}
