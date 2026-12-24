//! The disks of a PC as a tree of files: no disk and no root.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use losos_home_disks::{Blocks, Home, Layout, Mounts};

const ESP: &str = "F4535585-242A-489B-B85A-BCD198765E76";
const TAG: &str = "losos-home-f4535585-242a-489b-b85a";

/// A sysfs of its own for each test, removed when the test ends.
struct Sys(PathBuf);

impl Sys {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("home-disks-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("class/block")).unwrap();
        Self(dir)
    }

    fn device(&self, path: &str, size: u64) -> PathBuf {
        let dir = self.0.join("devices").join(path);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("size"), format!("{}\n", size / 512)).unwrap();
        let name = dir.file_name().unwrap();
        symlink(&dir, self.0.join("class/block").join(name)).unwrap();
        dir
    }

    fn partition(&self, path: &str, label: &str, uuid: &str) {
        let dir = self.device(path, 1 << 20);
        fs::write(dir.join("partition"), "1\n").unwrap();
        let uevent = format!("DEVTYPE=partition\nPARTNAME={label}\nPARTUUID={uuid}\n");
        fs::write(dir.join("uevent"), uevent).unwrap();
    }

    /// The system on nvme0n1, two disks of its own and one of another's.
    fn pc(name: &str) -> Self {
        let sys = Self::new(name);
        sys.device("nvme0n1", 100 << 30);
        sys.partition("nvme0n1/nvme0n1p1", "esp", ESP);
        sys.partition("nvme0n1/nvme0n1p2", "losos_1", "11111111-aaaa-bbbb-cccc-1");
        sys.partition("nvme0n1/nvme0n1p7", "losos-home+2", "2-3");
        sys.device("sda", 50 << 30);
        sys.partition("sda/sda1", TAG, "33333333-aaaa-bbbb-cccc-1");
        sys.device("sdb", 50 << 30);
        sys.partition("sdb/sdb1", TAG, "44444444-aaaa-bbbb-cccc-1");
        sys.device("sdc", 50 << 30);
        let other = "losos-home-99999999-242a-489b-b85a";
        sys.partition("sdc/sdc1", other, "55555555-aaaa-bbbb-cccc-1");
        let verity = sys.device("dm-0", 1 << 30).join("slaves");
        fs::create_dir_all(&verity).unwrap();
        symlink("../../nvme0n1/nvme0n1p2", verity.join("nvme0n1p2")).unwrap();
        sys
    }

    fn blocks(&self) -> Blocks {
        Blocks::new(&self.0)
    }
}

impl Drop for Sys {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
    assert!(names("sdc").is_empty());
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
        let others = layout(disk).others();
        layout(disk).write(&others, &out).unwrap();
        others
    };
    assert!(write("sdc").is_empty());
    assert!(!out.exists());

    assert_eq!(write("nvme0n1"), ["sda", "sdb"]);
    let read = |file: &str| fs::read_to_string(out.join(file)).unwrap();
    assert_eq!(
        read("40-home.conf.d/losos-home-disks.conf"),
        "[Partition]\nLabel=losos-home+2\nFormat=btrfs\nGrowFileSystem=no\nWeight=750\n"
    );
    assert_eq!(
        read("30-root.conf.d/losos-home-disks.conf"),
        "[Partition]\nWeight=500\n"
    );
}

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
fn home_misses_the_disks_it_does_not_have() {
    let sys = Sys::pc("home");
    let blocks = sys.blocks();
    let home = Home::new(&blocks, &sys.0);
    assert!(home.missing("nvme0n1").is_err());
    assert_eq!(home.missing("sdc"), Ok(Vec::new()));

    let devices = sys.0.join("fs/btrfs/789f24fd/devices");
    fs::create_dir_all(devices.join("nvme0n1p7")).unwrap();
    fs::create_dir_all(devices.join("sda1")).unwrap();
    assert_eq!(
        home.missing("nvme0n1"),
        Ok(vec![PathBuf::from("/dev/sdb1")])
    );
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
