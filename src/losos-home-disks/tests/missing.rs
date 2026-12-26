//! What becomes of a system when one of its disks is not there.
mod pc;

use std::fs;
use std::time::{Duration, Instant};

use losos_home_disks::{Absent, Layout};
use pc::Sys;

#[test]
fn a_disk_that_is_late_is_waited_for() {
    let sys = Sys::pc("wait");
    let blocks = sys.blocks();
    let layout = |disk| Layout {
        blocks: &blocks,
        disk,
    };
    let patience = Duration::from_millis(300);
    let waited = |disk| {
        let start = Instant::now();
        layout(disk).wait(patience);
        start.elapsed()
    };
    assert!(waited("nvme0n1") < patience);
    fs::remove_file(sys.0.join("class/block/sdb1")).unwrap();
    assert!(waited("nvme0n1") >= patience);
    assert!(waited("sdc") < patience);
}

#[test]
fn a_reset_without_the_other_disks_leaves_room_for_them() {
    let sys = Sys::pc("alone");
    for partition in ["sda1", "sdb1"] {
        fs::remove_file(sys.0.join("class/block").join(partition)).unwrap();
    }
    let (blocks, out) = (sys.blocks(), sys.0.join("repart.d"));
    let layout = Layout {
        blocks: &blocks,
        disk: "nvme0n1",
    };
    layout.write(&layout.others().unwrap(), &out).unwrap();
    assert_eq!(
        fs::read_to_string(out.join("40-home.conf.d/losos-home-disks.conf")).unwrap(),
        "[Partition]\nLabel=losos-home+2\nFormat=btrfs\nWeight=1000\n"
    );
}

#[test]
fn a_missing_disk_is_told_from_those_that_are_there() {
    let sys = Sys::pc("absent");
    let blocks = sys.blocks();
    fs::create_dir_all(sys.0.join("devices/sda/device")).unwrap();
    fs::write(sys.0.join("devices/sda/device/model"), "WDC WD40EFRX   \n").unwrap();
    assert_eq!(
        Absent::home(&blocks, "nvme0n1").as_deref(),
        Some("nvme0n1p7")
    );
    assert_eq!(Absent::home(&blocks, "sda"), None);

    let show = |lines: &str| {
        let start = "Label: 'losos-home+2'  uuid: 06f66001-e7f1-40c2-ac01-13ea4b2b14c2\n\
                     \tTotal devices 3 FS bytes used 160.00KiB\n\
                     \tdevid    1 size 40.00GiB used 20.00MiB path /dev/nvme0n1p7\n\
                     \tdevid    2 size 50.00GiB used 0.00B path /dev/sda1\n";
        Absent::parse(&blocks, &format!("{start}{lines}"))
    };
    let whole = show("\tdevid    3 size 50.00GiB used 0.00B path /dev/sdb1\n\n");
    assert_eq!(whole, None);
    assert_eq!(Absent::parse(&blocks, ""), None);
    let message = show("\t*** Some devices missing\n\n")
        .unwrap()
        .message(&blocks);
    assert!(message.contains("3 disks, and only 2"), "{message}");
    assert!(message.contains("53 GB  WDC WD40EFRX\n"), "{message}");
    assert!(message.contains("nvme0n1"), "{message}");
    assert!(message.lines().all(|line| line.len() < 80), "{message}");
}
