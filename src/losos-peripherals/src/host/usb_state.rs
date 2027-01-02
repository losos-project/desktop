//! One USB machine, as the router keeps it in mind: the controllers it is
//! given, whether it is up, and since when it has had nothing to do.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use super::UsbMachine;

pub(super) struct UsbState {
    unit: String,
    stays: bool,
    controllers: BTreeSet<String>,
    up: bool,
    /// Since when it has been asked to start, until it listens.
    starting: Option<Instant>,
    /// Since when it has had nothing plugged into it.
    idle: Option<Instant>,
}

impl UsbState {
    /// Every machine of the configuration's, by its vsock address.
    pub(super) fn of(machines: &[UsbMachine]) -> BTreeMap<u32, Self> {
        machines
            .iter()
            .map(|usb| (usb.machine.cid, Self::new(usb)))
            .collect()
    }

    fn new(usb: &UsbMachine) -> Self {
        Self {
            unit: usb.machine.unit.clone(),
            stays: usb.stays(),
            controllers: Self::listed(&usb.devices),
            up: false,
            starting: None,
            idle: None,
        }
    }

    /// The PCI functions the passthrough unit lists, `0000:00:14.0`, one a
    /// line.
    fn listed(list: &Path) -> BTreeSet<String> {
        let listed = fs::read_to_string(list).unwrap_or_default();
        listed.lines().map(str::to_owned).collect()
    }

    pub(super) fn stays(&self) -> bool {
        self.stays
    }

    pub(super) fn holds(&self, controller: &str) -> bool {
        self.controllers.contains(controller)
    }

    pub(super) fn has_controllers(&self) -> bool {
        !self.controllers.is_empty()
    }

    /// Whether the host gave up a controller of its, which is no use then
    /// before the machine runs.
    pub(super) fn has_taken(&self) -> bool {
        self.controllers.iter().any(|function| {
            fs::read_link(format!("/sys/bus/pci/devices/{function}/driver"))
                .is_ok_and(|driver| driver.ends_with("vfio-pci"))
        })
    }

    /// Its unit, when it is to be started now.
    pub(super) fn start(&mut self) -> Option<String> {
        if self.up || self.starting.is_some() {
            return None;
        }
        self.starting = Some(Instant::now());
        Some(self.unit.clone())
    }

    /// The same, when a start came to nothing, or it stays on and went.
    pub(super) fn start_again(&mut self) -> Option<String> {
        let late = |since: Instant| since.elapsed() >= Duration::from_secs(30);
        let again = match self.starting {
            Some(since) => late(since),
            None => self.stays && !self.up && self.has_controllers(),
        };
        if !again {
            return None;
        }
        self.starting = None;
        self.start()
    }

    pub(super) fn came(&mut self) {
        self.up = true;
        self.starting = None;
        self.idle = Some(Instant::now());
    }

    pub(super) fn went(&mut self) {
        self.up = false;
        self.starting = None;
        self.idle = None;
    }

    /// Its unit, when it is to be stopped: it is up, does not stay on, and has
    /// not been busy for a minute.
    pub(super) fn stop_if_idle(&mut self, busy: bool) -> Option<String> {
        if !self.up || self.stays || busy {
            self.idle = None;
            return None;
        }
        let since = *self.idle.get_or_insert_with(Instant::now);
        if since.elapsed() < Duration::from_mins(1) {
            return None;
        }
        self.idle = None;
        Some(self.unit.clone())
    }
}

#[cfg(test)]
mod tests;
