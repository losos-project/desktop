//! The rules the configuration writes, and how one matches a report.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::ids::Ids;
use crate::report::devices;

/// One choice the configuration makes about the machine.
///
/// A rule names what it matches by up to three selectors, all of which must
/// hold: a device (`classes`, with `vendor` and `devices_file`), the hypervisor
/// facter detected (`virtualisation`), and the CPU's vendor (`cpu_vendor`).
/// A rule with none of them never matches.
#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    /// Shown in the log and in plan.json.
    pub name: String,
    /// The facter hardware classes a matching device may be listed under,
    /// such as `graphics_card`, or `usb` and `fingerprint` for a reader that
    /// hwinfo may file under either.
    #[serde(default)]
    pub classes: Vec<String>,
    /// The PCI or USB vendor ID a matching device has.
    #[serde(default)]
    pub vendor: Option<u16>,
    /// The IDs in `devices_file`, read with the rules.
    #[serde(skip)]
    pub devices: Option<Ids>,
    /// IDs that match, as a JSON array in a file: a bare device ID, of
    /// `vendor`'s, or a `vvvv:dddd` pair. The lists are build products:
    /// NVIDIA's table of the GPUs its driver supports, libfprint's of the
    /// readers it drives. Every device in `classes` from `vendor` matches
    /// when this is absent.
    #[serde(default)]
    pub devices_file: Option<PathBuf>,
    /// facter's `virtualisation` values that match, `none` for bare metal.
    #[serde(default)]
    pub virtualisation: Option<Vec<String>>,
    /// The CPU vendor string that matches, such as `GenuineIntel`.
    #[serde(default)]
    pub cpu_vendor: Option<String>,
    /// Modules to load when the rule matches.
    #[serde(default)]
    pub load: Vec<String>,
    /// Modules that must not bind the device when the rule matches.
    #[serde(default)]
    pub blacklist: Vec<String>,
    /// Modules to load instead when one of `load` did not come up, so a
    /// driver that refuses the card leaves the machine with the driver it
    /// would have had without the rule rather than with none.
    #[serde(default)]
    pub fallback: Vec<String>,
    /// Flags for units to test.
    #[serde(default)]
    pub flags: Vec<String>,
    /// Modules only this rule may have loaded: blacklisted when it did not
    /// match. NVIDIA's modules claim every NVIDIA display controller by
    /// alias, older cards too, so without this udev would load them beside
    /// nouveau. It cannot be a blacklist in /etc: systemd-modules-load
    /// honours blacklists even for the modules it loads by name, so a
    /// blacklisted module could never be loaded by a rule.
    #[serde(default)]
    pub reserve: Vec<String>,
}

impl Rule {
    /// What in the report this rule matched, or None. A rule that matched
    /// without a device selector names the facts it matched on instead.
    pub(crate) fn matches(&self, report: &Value) -> Option<Vec<String>> {
        if self.classes.is_empty() && self.virtualisation.is_none() && self.cpu_vendor.is_none() {
            return None;
        }
        let mut found = Vec::new();
        if let Some(wanted) = &self.virtualisation {
            let virt = report["virtualisation"].as_str()?;
            wanted.iter().any(|w| w == virt).then_some(())?;
            found.push(format!("virtualisation {virt}"));
        }
        if let Some(wanted) = &self.cpu_vendor {
            report["hardware"]["cpu"]
                .as_array()?
                .iter()
                .any(|cpu| cpu["vendor_name"].as_str() == Some(wanted))
                .then_some(())?;
            found.push(format!("cpu {wanted}"));
        }
        if !self.classes.is_empty() {
            let before = found.len();
            // One device can be listed under two classes; say it once.
            let mut seen = BTreeSet::new();
            found.extend(
                self.classes
                    .iter()
                    .flat_map(|class| devices(report, class))
                    .filter(|d| self.vendor.is_none_or(|v| d.vendor == v))
                    .filter(|d| {
                        self.devices
                            .as_ref()
                            .is_none_or(|ids| ids.contains(self.vendor, d))
                    })
                    .filter(|d| seen.insert((d.bus_id.clone(), d.vendor, d.device)))
                    .map(|d| format!("{} {:04x}:{:04x} {}", d.bus_id, d.vendor, d.device, d.model)),
            );
            (found.len() > before).then_some(())?;
        }
        Some(found)
    }
}

#[derive(Debug, Deserialize)]
struct RulesFile {
    rules: Vec<Rule>,
}

/// Reads the rules, and any device list each one names, so that matching
/// itself never touches the file system.
///
/// # Errors
/// If a file cannot be read, or is not what it should be.
pub fn read_rules(path: &Path) -> io::Result<Vec<Rule>> {
    let RulesFile { rules } = serde_json::from_slice(&fs::read(path)?)?;
    rules
        .into_iter()
        .map(|mut rule| {
            if let Some(file) = rule.devices_file.take() {
                rule.devices = Some(serde_json::from_slice(&fs::read(&file)?)?);
            }
            Ok(rule)
        })
        .collect()
}
