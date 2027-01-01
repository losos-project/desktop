//! `battery` and `ac` on a fake root.

use std::fs;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::intel::VOLTAGE_MSR;

fn fake_root() -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "losos-power-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn file(root: &Path, name: &str, text: &str) -> PathBuf {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn battery_saves_power_and_ac_puts_everything_back() {
    let root = fake_root();
    let aspm = file(
        &root,
        ASPM,
        "[default] performance powersave powersupersave\n",
    );
    let pci = file(
        &root,
        "sys/bus/pci/devices/0000:00:1f.3/power/control",
        "on\n",
    );
    let sata = file(
        &root,
        "sys/class/scsi_host/host0/link_power_management_policy",
        "max_performance\n",
    );
    let usb = file(&root, "sys/bus/usb/devices/1-2/power/control", "on\n");
    let keyboard = file(&root, "sys/bus/usb/devices/1-3/power/control", "on\n");
    file(&root, "sys/bus/usb/devices/1-3:1.0/bInterfaceClass", "03\n");
    file(&root, "sys/bus/usb/devices/1-2:1.0/bInterfaceClass", "08\n");
    // A powertop that sets what the real one sets, to a fake tree.
    let powertop = file(
        &root,
        "powertop",
        &format!(
            "#!/bin/sh\necho auto > {}\necho auto > {}\necho auto > {}\necho min_power > {}\n",
            pci.display(),
            usb.display(),
            keyboard.display(),
            sata.display()
        ),
    );
    let mut mode = fs::metadata(&powertop).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut mode, 0o755);
    fs::set_permissions(&powertop, mode).unwrap();

    let settings = Settings {
        powertop: Some(powertop),
        aspm: true,
        ..Settings::default()
    };
    battery(&root, &settings).unwrap();

    assert_eq!(read(&aspm).unwrap(), "powersupersave");
    assert_eq!(read(&pci).unwrap(), "auto");
    assert_eq!(read(&usb).unwrap(), "auto");
    assert_eq!(read(&sata).unwrap(), "min_power");
    // The keyboard's device is kept awake, the storage stick's is not.
    assert_eq!(read(&keyboard).unwrap(), "on");
    assert!(active(&root));

    // A second event does not take the changed values for the
    // machine's own.
    battery(&root, &settings).unwrap();

    ac(&root).unwrap();
    assert_eq!(read(&aspm).unwrap(), "default");
    assert_eq!(read(&pci).unwrap(), "on");
    assert_eq!(read(&usb).unwrap(), "on");
    assert_eq!(read(&sata).unwrap(), "max_performance");
    assert!(!active(&root));
    // Nothing to undo is not an error.
    ac(&root).unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_intel_cpu_gets_its_offsets_and_a_virtual_one_does_not() {
    let settings = Settings {
        intel: vec![(Plane::Core, -30), (Plane::Cache, -30)],
        ..Settings::default()
    };

    let bare = fake_root();
    file(
        &bare,
        "proc/cpuinfo",
        "vendor_id\t: GenuineIntel\nflags\t\t: fpu msr\n",
    );
    let msr = file(&bare, "dev/cpu/0/msr", "");
    battery(&bare, &settings).unwrap();
    // The last write to the MSR is the read command for the last plane.
    let mut written = [0u8; 8];
    fs::File::open(&msr)
        .unwrap()
        .read_exact_at(&mut written, VOLTAGE_MSR)
        .unwrap();
    assert_eq!(u64::from_le_bytes(written), read_command(Plane::Cache));
    let _ = fs::remove_dir_all(&bare);

    let vm = fake_root();
    file(
        &vm,
        "proc/cpuinfo",
        "vendor_id\t: GenuineIntel\nflags\t\t: fpu hypervisor\n",
    );
    let msr = file(&vm, "dev/cpu/0/msr", "");
    battery(&vm, &settings).unwrap();
    assert_eq!(fs::metadata(&msr).unwrap().len(), 0);
    let _ = fs::remove_dir_all(&vm);
}

#[test]
fn only_a_gpu_that_lists_a_voltage_offset_gets_one() {
    let root = fake_root();
    let new = file(
        &root,
        "sys/class/drm/card0/device/pp_od_clk_voltage",
        "OD_VDDGFX_OFFSET:\n0mV\n",
    );
    let old = file(
        &root,
        "sys/class/drm/card1/device/pp_od_clk_voltage",
        "OD_SCLK:\n0: 300Mhz\n",
    );
    let settings = Settings {
        amdgpu: Some(-30),
        ..Settings::default()
    };
    battery(&root, &settings).unwrap();
    // The commit is written last; the offset was written before it.
    assert_eq!(read(&new).unwrap(), "c");
    assert_eq!(read(&old).unwrap(), "OD_SCLK:\n0: 300Mhz");
    ac(&root).unwrap();
    assert_eq!(read(&new).unwrap(), "c");
    let _ = fs::remove_dir_all(&root);
}
