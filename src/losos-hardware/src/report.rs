//! The devices in nixos-facter's report.

use serde::Serialize;
use serde_json::Value;

/// A device in facter's report, the fields the rules look at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Device {
    pub vendor: u16,
    pub device: u16,
    /// The PCI address or other bus ID, so the log says which device it was.
    pub bus_id: String,
    pub model: String,
}

/// The devices facter lists under `class`.
///
/// hwinfo gives a vendor or device as `{"hex": "10de", "value": 4318}` when
/// it read the number from the bus, and as a bare name for the devices it
/// made up itself, such as virtio's; those have no number to match, so they
/// are skipped rather than guessed at.
pub fn devices<'a>(report: &'a Value, class: &str) -> impl Iterator<Item = Device> + 'a {
    report["hardware"][class]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            Some(Device {
                vendor: number(&entry["vendor"])?,
                device: number(&entry["device"])?,
                bus_id: entry["sysfs_bus_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                model: entry["model"].as_str().unwrap_or_default().to_owned(),
            })
        })
}

fn number(field: &Value) -> Option<u16> {
    field["value"].as_u64().and_then(|n| u16::try_from(n).ok())
}
