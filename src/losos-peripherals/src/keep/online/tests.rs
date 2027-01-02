use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::Online;
use crate::route::{route, Route};
use crate::usb::Device;

/// A sysfs with USB devices in it, gone when dropped.
struct Sys(PathBuf);

impl Sys {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("losos-online-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bus/usb/devices")).unwrap();
        Self(fs::canonicalize(&dir).unwrap())
    }

    /// A device of one interface with this class at `busid`.
    fn plug(&self, controller: &str, busid: &str, class: u8) {
        let bus = busid.split('-').next().unwrap();
        let dir = self
            .0
            .join(format!("devices/pci0000:00/{controller}/usb{bus}/{busid}"));
        fs::create_dir_all(&dir).unwrap();
        let mut raw = vec![18, 1, 0, 2, 0, 0, 0, 64, 1, 0, 1, 0, 0, 1, 1, 2, 3, 1];
        raw.extend([9, 2, 18, 0, 1, 1, 0, 0x80, 50]);
        raw.extend([9, 4, 0, 0, 0, class, 0, 0, 0]);
        fs::write(dir.join("descriptors"), raw).unwrap();
        symlink(&dir, self.0.join("bus/usb/devices").join(busid)).unwrap();
    }

    /// Puts PCI functions, each with its class, into one IOMMU group.
    fn group(&self, members: &[(&str, &str)]) {
        let group = self.0.join("group/devices");
        fs::create_dir_all(&group).unwrap();
        for (address, class) in members {
            let pci = self.0.join("bus/pci/devices").join(address);
            fs::create_dir_all(&pci).unwrap();
            fs::write(pci.join("class"), class).unwrap();
            symlink(self.0.join("group"), pci.join("iommu_group")).unwrap();
            symlink(&pci, group.join(address)).unwrap();
        }
    }

    fn online(&self, kept: &[&str]) -> Vec<String> {
        let kept: BTreeSet<String> = kept.iter().map(|k| (*k).to_owned()).collect();
        let by_class = |device: &Device| -> Route { route(device, []) };
        let online = Online::find(Path::new(&self.0), &kept, by_class);
        online.controllers().iter().cloned().collect()
    }
}

impl Drop for Sys {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_camera_keeps_its_controller_online_and_a_stick_does_not() {
    let sys = Sys::new("camera");
    sys.plug("0000:00:14.0", "1-7", 0x0e);
    sys.plug("0000:00:15.0", "3-1", 0x08);
    sys.plug("0000:00:16.0", "5-1", 0x09);
    assert_eq!(sys.online(&[]), ["0000:00:14.0"]);
}

#[test]
fn what_the_host_keeps_stays_the_hosts() {
    let sys = Sys::new("kept");
    sys.plug("0000:00:14.0", "1-7", 0x0e);
    sys.plug("0000:00:15.0", "3-1", 0x01);
    assert_eq!(sys.online(&["0000:00:14.0"]), ["0000:00:15.0"]);
}

#[test]
fn a_security_key_left_in_stays_online() {
    let sys = Sys::new("key");
    sys.plug("0000:00:14.0", "1-2", 0x0b);
    assert_eq!(sys.online(&[]), ["0000:00:14.0"]);
}

#[test]
fn controllers_of_one_iommu_group_go_together() {
    let sys = Sys::new("group");
    sys.plug("0000:05:00.3", "1-1", 0x01);
    sys.group(&[
        ("0000:05:00.3", "0x0c0330\n"),
        ("0000:05:00.4", "0x0c0330\n"),
        ("0000:05:00.6", "0x040300\n"),
    ]);
    assert_eq!(sys.online(&[]), ["0000:05:00.3", "0000:05:00.4"]);
}
