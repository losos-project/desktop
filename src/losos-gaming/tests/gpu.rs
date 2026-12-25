//! Which cards can go to the machine, on a sysfs made for the test.

use std::fs;
use std::os::unix::fs::symlink;

use losos_gaming::gpu::{choose, gpus};

/// A sysfs with `devices`, each `(address, class, group, driver)`.
fn sysfs(devices: &[(&str, &str, u32, Option<&str>)]) -> tempdir::Dir {
    let dir = tempdir::Dir::new();
    let pci = dir.0.join("bus/pci/devices");
    for (address, class, group, driver) in devices {
        let dev = dir.0.join("devices/pci").join(address);
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("class"), format!("{class}\n")).unwrap();
        fs::write(dev.join("vendor"), "0x1002\n").unwrap();
        fs::write(dev.join("device"), "0x744c\n").unwrap();
        fs::write(
            dev.join("boot_vga"),
            if *address == "0000:00:02.0" {
                "1\n"
            } else {
                "0\n"
            },
        )
        .unwrap();
        if let Some(driver) = driver {
            let d = dir.0.join("bus/pci/drivers").join(driver);
            fs::create_dir_all(&d).unwrap();
            symlink(&d, dev.join("driver")).unwrap();
        }
        let g = dir
            .0
            .join("kernel/iommu_groups")
            .join(group.to_string())
            .join("devices");
        fs::create_dir_all(&g).unwrap();
        symlink(&dev, g.join(address)).unwrap();
        symlink(
            dir.0.join("kernel/iommu_groups").join(group.to_string()),
            dev.join("iommu_group"),
        )
        .unwrap();
        fs::create_dir_all(&pci).unwrap();
        symlink(&dev, pci.join(address)).unwrap();
    }
    dir
}

#[test]
fn a_card_goes_with_its_audio_and_its_bridge_stays_out() {
    let sys = sysfs(&[
        ("0000:00:02.0", "0x030000", 0, Some("i915")),
        ("0000:00:01.0", "0x060400", 1, Some("pcieport")),
        ("0000:01:00.0", "0x030000", 1, None),
        ("0000:01:00.1", "0x040300", 1, None),
    ]);
    let gpus = gpus(&sys.0, &[]);
    assert_eq!(gpus.len(), 2);
    let chosen = choose(&gpus).unwrap();
    assert_eq!(chosen.function.address, "0000:01:00.0");
    let takes: Vec<_> = chosen
        .takes
        .as_ref()
        .unwrap()
        .iter()
        .map(|f| f.address.as_str())
        .collect();
    assert_eq!(takes, ["0000:01:00.0", "0000:01:00.1"]);
}

#[test]
fn a_group_shared_with_another_device_keeps_the_card() {
    let sys = sysfs(&[
        ("0000:00:02.0", "0x030000", 0, Some("i915")),
        ("0000:01:00.0", "0x030000", 1, None),
        ("0000:02:00.0", "0x010802", 1, Some("nvme")),
    ]);
    let gpus = gpus(&sys.0, &[]);
    assert!(gpus[1].takes.as_ref().unwrap_err().contains("0000:02:00.0"));
    assert!(choose(&gpus).is_none());
}

#[test]
fn one_card_is_not_offered() {
    let sys = sysfs(&[("0000:00:02.0", "0x030000", 0, Some("i915"))]);
    assert!(choose(&gpus(&sys.0, &[])).is_none());
}

#[test]
fn a_kept_function_keeps_the_card() {
    let sys = sysfs(&[
        ("0000:00:02.0", "0x030000", 0, Some("i915")),
        ("0000:01:00.0", "0x030000", 1, None),
        ("0000:01:00.2", "0x0c0330", 1, Some("xhci_hcd")),
    ]);
    let keep = vec!["0000:01:00.2".to_owned()];
    assert!(gpus(&sys.0, &keep)[1].takes.is_err());
}

/// A directory removed when the test ends, without a crate for it.
mod tempdir {
    pub struct Dir(pub std::path::PathBuf);
    impl Dir {
        pub fn new() -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static N: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "losos-gaming-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
