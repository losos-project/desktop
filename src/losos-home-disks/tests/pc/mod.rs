//! The disks of a PC as a tree of files, so the tests need no disk and no root.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use losos_home_disks::Blocks;

pub const ESP: &str = "F4535585-242A-489B-B85A-BCD198765E76";
/// A `/usr`'s, from its verity hash: anyone can look it up.
pub const USR: &str = "11111111-aaaa-bbbb-cccc-111111111111";
pub const TAG: &str = "losos-home-f4535585-242a-489b-b85a";

/// A sysfs of its own for each test, removed when the test ends.
pub struct Sys(pub PathBuf);

impl Sys {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("home-disks-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("class/block")).unwrap();
        Self(dir)
    }

    pub fn device(&self, path: &str, size: u64) -> PathBuf {
        let dir = self.0.join("devices").join(path);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("size"), format!("{}\n", size / 512)).unwrap();
        let name = dir.file_name().unwrap();
        symlink(&dir, self.0.join("class/block").join(name)).unwrap();
        dir
    }

    pub fn partition(&self, path: &str, label: &str, uuid: &str) {
        let dir = self.device(path, 1 << 20);
        fs::write(dir.join("partition"), "1\n").unwrap();
        let uevent = format!("DEVTYPE=partition\nPARTNAME={label}\nPARTUUID={uuid}\n");
        fs::write(dir.join("uevent"), uevent).unwrap();
    }

    /// The system on nvme0n1, two disks of its own and one of another's.
    pub fn pc(name: &str) -> Self {
        let sys = Self::new(name);
        sys.device("nvme0n1", 100 << 30);
        sys.partition("nvme0n1/nvme0n1p1", "esp", ESP);
        sys.partition("nvme0n1/nvme0n1p2", "losos_1", USR);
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

    pub fn blocks(&self) -> Blocks {
        Blocks::new(&self.0)
    }
}

impl Drop for Sys {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
