//! A device the router knows of, and how far it is on its way.

use super::Source;
use crate::route::Route;
use crate::usb::Device;

#[derive(Clone, Debug)]
pub(super) struct Placed {
    pub(super) device: Device,
    pub(super) route: Route,
    /// The machine it went to; none for the host, or while it waits.
    pub(super) machine: Option<String>,
    /// The disposable machine's vsock address, when it is one.
    pub(super) disposable: Option<u32>,
    /// Waiting for its machine to start, retried every few seconds.
    pub(super) pending: bool,
    /// Waiting for its machine to be wanted: a radio while Bluetooth is
    /// off, a device on the USB machine's controller while it starts.
    pub(super) parked: bool,
    pub(super) delivery: Delivery,
}

impl Placed {
    /// A device that has gone nowhere yet and waits for nothing.
    pub(super) fn new(device: Device, route: Route) -> Self {
        Self {
            device,
            route,
            machine: None,
            disposable: None,
            pending: false,
            parked: false,
            delivery: Delivery::None,
        }
    }
}

/// How a device gets into its machine, and whether it is there.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Delivery {
    None,
    /// A relay is under way for it, so a retry must not start another.
    Relaying,
    /// Its stream is relayed, and the machine's controller holds it.
    Relayed,
    /// There without a relay: passed through, or the host's own.
    Direct,
}

impl Delivery {
    /// What it is once a device from `source` was handed over.
    pub(super) fn of(source: Source) -> Self {
        match source {
            Source::Host => Self::Direct,
            Source::UsbMachine(_) => Self::Relaying,
        }
    }

    /// What it becomes once the device is known to be there.
    pub(super) fn arrived(self) -> Self {
        if self.relaying() {
            Self::Relayed
        } else {
            Self::Direct
        }
    }

    pub(super) fn relaying(self) -> bool {
        matches!(self, Self::Relaying | Self::Relayed)
    }

    /// In its machine and working.
    pub(super) fn attached(self) -> bool {
        matches!(self, Self::Relayed | Self::Direct)
    }
}
