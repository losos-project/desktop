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

mod amd;
mod intel;
mod state;
mod sysfs;
#[cfg(test)]
mod tests;

pub use amd::curve_argument;
use amd::{undervolt_amdgpu, undervolt_ryzen};
pub use intel::{offset_mv, read_command, write_command, Plane};
use intel::{undervolt_intel, VOLTAGE_MSR};
pub use state::{active, STATE};
use state::{state_file, write_state, Saved};
use sysfs::{cpu, put, read, ASPM};
pub use sysfs::{input_devices, selected_policy, tunables};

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

/// Switches to battery: remembers what will change, then saves power.
///
/// # Errors
/// If the state file cannot be written.
pub fn battery(root: &Path, settings: &Settings) -> io::Result<()> {
    // A second call while the first is still in force changes nothing, so a
    // device event that fires twice cannot make the second pass remember the
    // first one's settings as the machine's own.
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

/// Switches to AC: puts back what `battery` recorded.
///
/// # Errors
/// If the state file is there but cannot be read or removed.
pub fn ac(root: &Path) -> io::Result<()> {
    let text = match fs::read_to_string(state_file(root)) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let saved: Vec<Saved> = text.lines().filter_map(Saved::parse).collect();
    // The voltages go first, so a machine that was about to run something
    // heavy has its margin before the clocks rise.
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
            let now = read(file).map(|t| {
                if file.ends_with(ASPM) {
                    selected_policy(&t).unwrap_or_default().to_owned()
                } else {
                    t
                }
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
