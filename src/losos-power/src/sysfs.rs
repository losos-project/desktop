//! The files under `/sys` and `/proc` that say how the machine saves power.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The knob that PCIe ASPM's policy is read and written through.
pub(crate) const ASPM: &str = "sys/module/pcie_aspm/parameters/policy";

/// The policy the kernel lists in brackets, `default` in
/// `[default] performance powersave powersupersave`.
#[must_use]
pub fn selected_policy(text: &str) -> Option<&str> {
    let start = text.find('[')? + 1;
    let end = text[start..].find(']')? + start;
    Some(&text[start..end])
}

/// Every setting `powertop --auto-tune` can change that has a file to read
/// it back from, which is how it is put back on AC power: the unit files
/// of devices' runtime power management, SATA links' policy, the sound
/// codec's idle timeout and two kernel timers.
#[must_use]
pub fn tunables(root: &Path) -> Vec<PathBuf> {
    let mut files = vec![];
    for bus in list(&root.join("sys/bus")) {
        for device in list(&bus.join("devices")) {
            files.push(device.join("power/control"));
        }
    }
    for host in list(&root.join("sys/class/scsi_host")) {
        files.push(host.join("link_power_management_policy"));
    }
    for file in [
        "sys/module/snd_hda_intel/parameters/power_save",
        "sys/module/snd_ac97_codec/parameters/power_save",
        "proc/sys/kernel/nmi_watchdog",
        "proc/sys/vm/dirty_writeback_centisecs",
        ASPM,
    ] {
        files.push(root.join(file));
    }
    files.retain(|f| f.is_file());
    files.sort();
    files
}

/// The devices powertop must not let sleep: a USB device with a human
/// interface (keyboard, mouse, touchpad, a security key's keypad) lags
/// or drops its first keystroke when it has been suspended, and that is
/// worse than the milliwatt it saves. Returns each device's own
/// `power/control` file, found from its interface (`1-2:1.0` is on `1-2`).
#[must_use]
pub fn input_devices(root: &Path) -> Vec<PathBuf> {
    let usb = root.join("sys/bus/usb/devices");
    let mut found: Vec<PathBuf> = list(&usb)
        .into_iter()
        .filter(|iface| read(&iface.join("bInterfaceClass")).as_deref() == Some("03"))
        .filter_map(|iface| {
            let name = iface.file_name()?.to_str()?.split(':').next()?.to_owned();
            Some(usb.join(name).join("power/control"))
        })
        .filter(|f| f.is_file())
        .collect();
    found.sort();
    found.dedup();
    found
}

pub(crate) fn list(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| entries.filter_map(|e| Some(e.ok()?.path())).collect())
        .unwrap_or_default()
}

pub(crate) fn read(file: &Path) -> Option<String> {
    Some(fs::read_to_string(file).ok()?.trim().to_owned())
}

/// Writes `value` to a sysfs or procfs file.
pub(crate) fn put(file: &Path, value: &str) -> io::Result<()> {
    fs::write(file, value)
}

/// The vendor and whether a hypervisor is under it, from /proc/cpuinfo.
/// A virtual machine has no voltage to change, and some hypervisors
/// answer MSR writes with an error that kills the guest.
pub(crate) fn cpu(root: &Path) -> (Option<String>, bool) {
    let info = fs::read_to_string(root.join("proc/cpuinfo")).unwrap_or_default();
    let vendor = info
        .lines()
        .find_map(|l| l.strip_prefix("vendor_id")?.split_once(':'))
        .map(|(_, v)| v.trim().to_owned());
    let virtualised = info
        .lines()
        .any(|l| l.starts_with("flags") && l.split_whitespace().any(|f| f == "hypervisor"));
    (vendor, virtualised)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selected_policy_is_the_one_in_brackets() {
        assert_eq!(
            selected_policy("default performance [powersave] powersupersave\n"),
            Some("powersave")
        );
        assert_eq!(selected_policy("nothing selected"), None);
    }
}
