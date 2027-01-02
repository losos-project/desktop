//! The controllers of the USB machine that stays on.
//!
//! What is plugged in when the PC starts, and is no drive, is there to stay: a
//! laptop's camera and radio, a headset. Its controller goes to a machine
//! that never stops, away from the sticks of the other controllers.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::route::Route;
use crate::usb::Device;

/// The PCI functions of that machine, chosen once a boot.
#[derive(Debug, Default)]
pub struct Online {
    controllers: BTreeSet<String>,
}

impl Online {
    /// Looks at every device under `sys`, but on the controllers in `kept`,
    /// which the host keeps. `route` says where a device goes.
    pub fn find(
        sys: &Path,
        kept: &BTreeSet<String>,
        mut route: impl FnMut(&Device) -> Route,
    ) -> Self {
        let controllers = fs::read_dir(sys.join("bus/usb/devices"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Device::read(&entry.path()).ok())
            .filter(|device| !matches!(route(device), Route::Hub | Route::Storage))
            .filter_map(|device| device.controller)
            .filter(|controller| !kept.contains(controller))
            .flat_map(|controller| Self::together(sys, controller))
            .collect();
        Self { controllers }
    }

    /// A controller and the others in its IOMMU group, which can only go to
    /// one machine together.
    fn together(sys: &Path, controller: String) -> BTreeSet<String> {
        let group = sys
            .join("bus/pci/devices")
            .join(&controller)
            .join("iommu_group/devices");
        let usb = |member: &fs::DirEntry| {
            fs::read_to_string(member.path().join("class"))
                .is_ok_and(|class| class.starts_with("0x0c03"))
        };
        fs::read_dir(group)
            .into_iter()
            .flatten()
            .flatten()
            .filter(usb)
            .map(|member| member.file_name().to_string_lossy().into_owned())
            .chain([controller])
            .collect()
    }

    /// Their addresses, such as `0000:00:14.0`.
    #[must_use]
    pub fn controllers(&self) -> &BTreeSet<String> {
        &self.controllers
    }
}

#[cfg(test)]
mod tests;
