//! Which of the PC's drives can be opened, and what they are called.

use std::path::PathBuf;

use losos_files::{Blocks, Drive};

/// A PC with Windows, an old Linux and a disc beside the system.
struct Pc;

impl Pc {
    fn drives(sys: &str) -> Vec<Drive> {
        let sys = PathBuf::from(sys);
        Blocks::read(include_bytes!("lsblk.json"))
            .unwrap()
            .drives(&sys)
    }

    fn lines(sys: &str) -> Vec<String> {
        Self::drives(sys).iter().map(ToString::to_string).collect()
    }
}

#[test]
fn offers_what_holds_files_and_is_not_the_systems() {
    assert_eq!(
        Pc::lines("/nonexistent"),
        [
            "vda7\tGames\tntfs\t107374182400",
            "nvme0n1p3\tWindows\tntfs\t499298337280",
            "nvme0n1p5\t686 MB drive\tBitLocker\t685768704",
            "sda1\tdata\tbtrfs\t2000397795328",
            "sdb\t32 GB drive\texfat\t31914983424",
            "sdc1\t1.5 TB drive\text4\t1500301910016",
            "sr0\tHoliday 2019\tiso9660\t734003200",
        ]
    );
}

#[test]
fn leaves_the_other_disks_of_a_mounted_btrfs() {
    let sys = std::env::temp_dir().join(format!("losos-files-{}", std::process::id()));
    std::fs::create_dir_all(sys.join("fs/btrfs/6b1f/devices/sda1")).unwrap();
    let lines = Pc::lines(&sys.to_string_lossy());
    std::fs::remove_dir_all(&sys).unwrap();
    assert!(
        lines.iter().all(|line| !line.starts_with("sda1")),
        "{lines:?}"
    );
    assert_eq!(lines.len(), 6);
}

#[test]
fn what_is_not_lsblks_is_an_error() {
    assert!(Blocks::read(b"").is_err());
    assert!(Blocks::read(br#"{"blockdevices": 1}"#).is_err());
}
