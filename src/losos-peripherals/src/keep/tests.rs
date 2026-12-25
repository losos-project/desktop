use super::*;

#[test]
fn a_keyboard_is_a_keyboard() {
    // An AT keyboard's, from a real /sys/class/input/input3.
    let ev = Bitmap::parse("120013");
    let key = Bitmap::parse("402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe");
    assert!(is_keyboard(&ev, &key));
    assert!(!is_pointer(
        &ev,
        &key,
        &Bitmap::default(),
        &Bitmap::default()
    ));
}

#[test]
fn a_power_button_is_not() {
    let ev = Bitmap::parse("3");
    let key = Bitmap::parse("10000000000000 0");
    assert!(!is_keyboard(&ev, &key));
}

#[test]
fn a_mouse_is_a_pointer() {
    let ev = Bitmap::parse("17");
    let key = Bitmap::parse("ff0000 0 0 0 0");
    let rel = Bitmap::parse("1943");
    assert!(is_pointer(&ev, &key, &rel, &Bitmap::default()));
}

#[test]
fn mounted_devices_skip_virtual_filesystems() {
    let info = "22 1 0:21 / /proc rw - proc proc rw\n\
                25 1 259:2 / / rw - ext4 /dev/nvme0n1p2 rw\n\
                26 25 254:0 / /usr ro - erofs /dev/mapper/usr ro\n";
    assert_eq!(mounted(info).collect::<Vec<_>>(), ["259:2", "254:0"]);
}

#[test]
fn every_disk_of_a_btrfs_home_is_a_mounted_one() {
    let sys = std::env::temp_dir().join(format!("losos-keep-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sys);
    let on = |controller: &str, disk: &str| {
        let path = sys.join(format!("devices/pci0000:00/{controller}/{disk}"));
        fs::create_dir_all(&path).unwrap();
        path
    };
    let root = on("0000:00:0d.0", "nvme0n1/nvme0n1p2");
    let home = on("0000:00:0d.0", "nvme0n1/nvme0n1p3");
    let usb = on("0000:00:14.0", "usb2/2-1/block/sda/sda1");
    on("0000:00:15.0", "usb4/4-1/block/sdb/sdb1");
    let link = |to: &Path, at: &str| {
        let at = sys.join(at);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(to, at).unwrap();
    };
    link(&root, "dev/block/259:2");
    link(&home, "fs/btrfs/0b1c/devices/nvme0n1p3");
    link(&usb, "fs/btrfs/0b1c/devices/sda1");
    fs::create_dir_all(sys.join("fs/btrfs/features")).unwrap();
    let info = "25 1 259:2 / / rw - ext4 /dev/nvme0n1p2 rw\n\
                40 25 0:44 / /home rw - btrfs /dev/nvme0n1p3 rw\n";
    let sys = fs::canonicalize(&sys).unwrap();
    assert!(mounted_disks(&sys, info).contains(&fs::canonicalize(&usb).unwrap()));
    let kept = kept(&sys, info);
    assert_eq!(
        kept.into_iter().collect::<Vec<_>>(),
        ["0000:00:0d.0", "0000:00:14.0"]
    );
    fs::remove_dir_all(&sys).unwrap();
}
