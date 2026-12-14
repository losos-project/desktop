//! What `losos-power` does to a machine's power settings, written against a
//! root directory so the tests can run it on a fake `/sys` and `/proc`.
//!
//! `battery` records the settings it is about to change in a state file and
//! changes them; `ac` puts them back from that file. Nothing here is fatal:
//! a knob the kernel refuses, a tool a machine lacks or a CPU that ignores
//! a voltage offset is logged and the next step runs, because half of the
//! savings are better than a laptop that tuned nothing.

use std::fs;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use tracing::{info, warn};

/// Where the settings `battery` changed are remembered, under the root.
pub const STATE: &str = "run/losos-power/state";

/// The MSR Intel's voltage planes are set through.
const VOLTAGE_MSR: u64 = 0x150;

/// A voltage plane of an Intel CPU, numbered as the MSR numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plane {
    Core = 0,
    Gpu = 1,
    Cache = 2,
    Uncore = 3,
    AnalogIo = 4,
}

impl Plane {
    pub fn parse(name: &str) -> Option<Plane> {
        Some(match name {
            "core" => Plane::Core,
            "gpu" => Plane::Gpu,
            "cache" => Plane::Cache,
            "uncore" => Plane::Uncore,
            "analogio" => Plane::AnalogIo,
            _ => return None,
        })
    }

    fn from_index(index: &str) -> Option<Plane> {
        [
            Plane::Core,
            Plane::Gpu,
            Plane::Cache,
            Plane::Uncore,
            Plane::AnalogIo,
        ]
        .into_iter()
        .find(|p| (*p as u8).to_string() == index)
    }
}

/// What the person asked for, as the unit's command line says it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// `powertop --auto-tune`, by this path.
    pub powertop: Option<PathBuf>,
    /// The PCIe ASPM policy `powersupersave`.
    pub aspm: bool,
    /// Offsets in millivolts for Intel CPUs' voltage planes.
    pub intel: Vec<(Plane, i32)>,
    /// A voltage offset in millivolts for AMD GPUs that allow one.
    pub amdgpu: Option<i32>,
    /// AMD CPUs' Curve Optimizer offset, by `ryzenadj` at this path.
    pub ryzenadj: Option<(PathBuf, i32)>,
}

/// The MSR value that sets `plane`'s offset to `mv` millivolts. The
/// offset is an 11 bit two's complement number of 1/1.024 mV steps in
/// bits 21 to 31; the high half is the command, 0x80000011 for a write
/// with the plane in bits 8 to 11 of it.
pub fn write_command(plane: Plane, mv: i32) -> u64 {
    let steps = (f64::from(mv) * 1.024).round() as i64;
    let offset = ((steps as u64) & 0xfff) << 21 & 0xffe0_0000;
    ((0x8000_0011u64 | ((plane as u64) << 8)) << 32) | offset
}

/// The MSR value that asks for `plane`'s offset to be read back.
pub fn read_command(plane: Plane) -> u64 {
    (0x8000_0010u64 | ((plane as u64) << 8)) << 32
}

/// The millivolts the offset field of a read-back MSR value holds.
pub fn offset_mv(msr: u64) -> i32 {
    let mut steps = ((msr >> 21) & 0x7ff) as i32;
    if steps >= 0x400 {
        steps -= 0x800;
    }
    (f64::from(steps) / 1.024).round() as i32
}

/// The knob that PCIe ASPM's policy is read and written through.
const ASPM: &str = "sys/module/pcie_aspm/parameters/policy";

/// The policy the kernel lists in brackets, `default` in
/// `[default] performance powersave powersupersave`.
pub fn selected_policy(text: &str) -> Option<&str> {
    let start = text.find('[')? + 1;
    let end = text[start..].find(']')? + start;
    Some(&text[start..end])
}

/// Every setting `powertop --auto-tune` can change that has a file to read
/// it back from, which is how it is put back on AC power: the unit files
/// of devices' runtime power management, SATA links' policy, the sound
/// codec's idle timeout and two kernel timers.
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

fn list(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| entries.filter_map(|e| Some(e.ok()?.path())).collect())
        .unwrap_or_default()
}

fn read(file: &Path) -> Option<String> {
    Some(fs::read_to_string(file).ok()?.trim().to_owned())
}

fn state_file(root: &Path) -> PathBuf {
    root.join(STATE)
}

/// Whether `battery` has run and `ac` has not undone it.
pub fn active(root: &Path) -> bool {
    state_file(root).is_file()
}

/// The vendor and whether a hypervisor is under it, from /proc/cpuinfo.
/// A virtual machine has no voltage to change, and some hypervisors
/// answer MSR writes with an error that kills the guest.
fn cpu(root: &Path) -> (Option<String>, bool) {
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

/// What `battery` sets back, one line each, tab separated.
enum Saved {
    /// A file and what it held.
    Knob(PathBuf, String),
    /// An Intel voltage plane that was given an offset.
    Plane(Plane),
    /// An amdgpu overdrive file that was given one.
    Amdgpu(PathBuf),
    /// `ryzenadj` was run.
    Ryzenadj(PathBuf),
}

impl Saved {
    fn line(&self) -> String {
        match self {
            Saved::Knob(file, value) => format!("knob\t{}\t{value}", file.display()),
            Saved::Plane(plane) => format!("plane\t{}", *plane as u8),
            Saved::Amdgpu(file) => format!("amdgpu\t{}", file.display()),
            Saved::Ryzenadj(path) => format!("ryzenadj\t{}", path.display()),
        }
    }

    fn parse(line: &str) -> Option<Saved> {
        let mut parts = line.splitn(3, '\t');
        let kind = parts.next()?;
        let first = parts.next()?;
        Some(match kind {
            "knob" => Saved::Knob(PathBuf::from(first), parts.next()?.to_owned()),
            "plane" => Saved::Plane(Plane::from_index(first)?),
            "amdgpu" => Saved::Amdgpu(PathBuf::from(first)),
            "ryzenadj" => Saved::Ryzenadj(PathBuf::from(first)),
            _ => return None,
        })
    }
}

/// Writes `value` to a sysfs or procfs file.
fn put(file: &Path, value: &str) -> io::Result<()> {
    fs::write(file, value)
}

/// Switches to battery: remembers what will change, then saves power.
/// A second call while the first is still in force changes nothing, so a
/// device event that fires twice cannot make the second pass remember the
/// first one's settings as the machine's own.
pub fn battery(root: &Path, settings: &Settings) -> io::Result<()> {
    if active(root) {
        info!("already on battery settings");
        return Ok(());
    }
    let mut saved: Vec<Saved> = tunables(root)
        .into_iter()
        .filter_map(|file| {
            let value = read(&file)?;
            // The policy file lists every policy; the selected one is
            // what goes back.
            let value = if file.ends_with(ASPM) {
                selected_policy(&value)?.to_owned()
            } else {
                value
            };
            Some(Saved::Knob(file, value))
        })
        .collect();

    // The state file comes first, so that a pass cut short by a crash is
    // still undone by `ac`. It is rewritten with the voltages at the end.
    write_state(root, &saved)?;

    if settings.aspm {
        match put(&root.join(ASPM), "powersupersave") {
            Ok(()) => info!("PCIe ASPM: powersupersave"),
            Err(e) => warn!("PCIe ASPM stays as it is: {e}"),
        }
    }

    if let Some(powertop) = &settings.powertop {
        match Command::new(powertop).arg("--auto-tune").output() {
            Ok(out) if out.status.success() => info!("powertop --auto-tune done"),
            Ok(out) => warn!(
                "powertop --auto-tune failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            Err(e) => warn!("cannot run powertop: {e}"),
        }
        // After it, since it sets every USB device to sleep.
        for file in input_devices(root) {
            if let Err(e) = put(&file, "on") {
                warn!("{}: {e}", file.display());
            }
        }
    }

    let (vendor, virtualised) = cpu(root);
    if !virtualised {
        if vendor.as_deref() == Some("GenuineIntel") {
            saved.extend(undervolt_intel(root, &settings.intel));
        }
        if vendor.as_deref() == Some("AuthenticAMD") {
            if let Some((path, offset)) = &settings.ryzenadj {
                saved.extend(undervolt_ryzen(path, *offset));
            }
        }
    }
    if let Some(mv) = settings.amdgpu {
        saved.extend(undervolt_amdgpu(root, mv));
    }

    write_state(root, &saved)
}

fn write_state(root: &Path, saved: &[Saved]) -> io::Result<()> {
    let file = state_file(root);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut text = saved.iter().map(Saved::line).collect::<Vec<_>>().join("\n");
    text.push('\n');
    fs::write(file, text)
}

/// Writes each plane's offset through the first CPU's MSR device and reads
/// it back. A CPU whose firmware locks the voltage interface either
/// refuses the write or keeps the old value; either is logged, and the
/// plane is not recorded, so `ac` has nothing to undo for it.
fn undervolt_intel(root: &Path, planes: &[(Plane, i32)]) -> Vec<Saved> {
    if planes.is_empty() {
        return vec![];
    }
    let device = root.join("dev/cpu/0/msr");
    if !device.exists() {
        // Under the root override there is no modprobe to run.
        if root == Path::new("/") {
            let _ = Command::new("modprobe").arg("msr").status();
        }
    }
    let Ok(msr) = fs::OpenOptions::new().read(true).write(true).open(&device) else {
        warn!("no MSR device: Intel undervolt skipped (kernel lockdown, or no msr module)");
        return vec![];
    };
    let mut done = vec![];
    for &(plane, mv) in planes {
        match set_plane(&msr, plane, mv) {
            Ok(()) => {
                info!("{plane:?} voltage {mv} mV");
                done.push(Saved::Plane(plane));
            }
            Err(e) => warn!("{plane:?} voltage stays as it is: {e}"),
        }
    }
    done
}

fn set_plane(msr: &fs::File, plane: Plane, mv: i32) -> io::Result<()> {
    msr.write_all_at(&write_command(plane, mv).to_le_bytes(), VOLTAGE_MSR)?;
    msr.write_all_at(&read_command(plane).to_le_bytes(), VOLTAGE_MSR)?;
    let mut back = [0u8; 8];
    msr.read_exact_at(&mut back, VOLTAGE_MSR)?;
    let got = offset_mv(u64::from_le_bytes(back));
    // The encoding rounds to 1/1.024 mV, so a millivolt either way is the
    // same request.
    if (got - mv).abs() > 1 {
        return Err(io::Error::other(format!(
            "asked for {mv} mV, the CPU reports {got} mV: its voltage interface is locked"
        )));
    }
    Ok(())
}

/// The Curve Optimizer offset the `ryzenadj` argument takes: a negative
/// offset counts down from 0x100000.
pub fn curve_argument(offset: i32) -> u32 {
    if offset < 0 {
        0x10_0000 - offset.unsigned_abs()
    } else {
        offset.unsigned_abs()
    }
}

fn undervolt_ryzen(ryzenadj: &Path, offset: i32) -> Vec<Saved> {
    // ryzenadj reaches the CPU's power management through the ryzen_smu
    // module, which a machine without that CPU never loads.
    let _ = Command::new("modprobe").arg("ryzen_smu").status();
    match Command::new(ryzenadj)
        .arg(format!("--set-coall={}", curve_argument(offset)))
        .output()
    {
        Ok(out) if out.status.success() => {
            info!("Curve Optimizer {offset}");
            vec![Saved::Ryzenadj(ryzenadj.to_owned())]
        }
        Ok(out) => {
            warn!(
                "ryzenadj: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            vec![]
        }
        Err(e) => {
            warn!("cannot run ryzenadj: {e}");
            vec![]
        }
    }
}

/// amdgpu's overdrive file, on a card whose generation takes a voltage
/// offset (RDNA 3 and newer list `OD_VDDGFX_OFFSET` in it). Overdrive is
/// off unless `amdgpu.ppfeaturemask` has bit 14 set, which the module
/// asks for when it enables this; without it the file is absent.
fn undervolt_amdgpu(root: &Path, mv: i32) -> Vec<Saved> {
    let mut done = vec![];
    for card in list(&root.join("sys/class/drm")) {
        let file = card.join("device/pp_od_clk_voltage");
        if !read(&file).is_some_and(|t| t.contains("OD_VDDGFX_OFFSET")) {
            continue;
        }
        let result = put(&file, &format!("vo {mv}")).and_then(|()| put(&file, "c"));
        match result {
            Ok(()) => {
                info!("{}: GPU voltage {mv} mV", card.display());
                done.push(Saved::Amdgpu(file));
            }
            Err(e) => warn!("{}: GPU voltage stays as it is: {e}", card.display()),
        }
    }
    done
}

/// Switches to AC: puts back what `battery` recorded. The voltages go
/// first, so a machine that was about to run something heavy has its
/// margin before the clocks rise.
pub fn ac(root: &Path) -> io::Result<()> {
    let text = match fs::read_to_string(state_file(root)) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let saved: Vec<Saved> = text.lines().filter_map(Saved::parse).collect();
    for item in &saved {
        match item {
            Saved::Plane(plane) => {
                let msr = fs::OpenOptions::new()
                    .write(true)
                    .open(root.join("dev/cpu/0/msr"))
                    .and_then(|f| {
                        f.write_all_at(&write_command(*plane, 0).to_le_bytes(), VOLTAGE_MSR)
                    });
                if let Err(e) = msr {
                    warn!("{plane:?} voltage: {e}");
                }
            }
            Saved::Amdgpu(file) => {
                if let Err(e) = put(file, "r").and_then(|()| put(file, "c")) {
                    warn!("{}: {e}", file.display());
                }
            }
            Saved::Ryzenadj(path) => {
                let _ = Command::new(path).arg("--set-coall=0").output();
            }
            Saved::Knob(..) => {}
        }
    }
    for item in &saved {
        if let Saved::Knob(file, value) = item {
            // Only what changed, so the log says what battery did.
            let now = read(file).map(|t| match file.ends_with(ASPM) {
                true => selected_policy(&t).unwrap_or_default().to_owned(),
                false => t,
            });
            if now.as_deref() != Some(value) {
                if let Err(e) = put(file, value) {
                    warn!("{}: {e}", file.display());
                }
            }
        }
    }
    fs::remove_file(state_file(root))?;
    info!("back on AC settings");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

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
    fn minus_fifty_millivolts_is_the_value_undervolt_tools_write() {
        // 0x80000011 for the core plane, offset f9a00000.
        assert_eq!(write_command(Plane::Core, -50), 0x8000_0011_f9a0_0000);
        // The cache is plane 2, the GPU plane 1.
        assert_eq!(write_command(Plane::Cache, -50), 0x8000_0211_f9a0_0000);
        assert_eq!(write_command(Plane::Gpu, 0), 0x8000_0111_0000_0000);
        assert_eq!(read_command(Plane::Core), 0x8000_0010_0000_0000);
    }

    #[test]
    fn an_offset_reads_back_as_the_millivolts_it_was_written_as() {
        for mv in [-100, -50, -30, -1, 0, 25] {
            let value = write_command(Plane::Core, mv) & 0xffff_ffff;
            assert!((offset_mv(value) - mv).abs() <= 1, "{mv}");
        }
    }

    #[test]
    fn the_selected_policy_is_the_one_in_brackets() {
        assert_eq!(
            selected_policy("default performance [powersave] powersupersave\n"),
            Some("powersave")
        );
        assert_eq!(selected_policy("nothing selected"), None);
    }

    #[test]
    fn a_negative_curve_offset_counts_down_from_the_top() {
        assert_eq!(curve_argument(-10), 1_048_566);
        assert_eq!(curve_argument(0), 0);
        assert_eq!(curve_argument(5), 5);
    }

    #[test]
    fn battery_saves_power_and_ac_puts_everything_back() {
        let root = fake_root();
        let aspm = file(
            &root,
            ASPM,
            "[default] performance powersave powersupersave\n",
        );
        let pci = file(&root, "sys/bus/pci/devices/0000:00:1f.3/power/control", "on\n");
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
        file(&bare, "proc/cpuinfo", "vendor_id\t: GenuineIntel\nflags\t\t: fpu msr\n");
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
}
