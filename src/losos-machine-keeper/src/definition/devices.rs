//! The devices of a machine.

use super::host::{HostPci, HostUsb};
use crate::definition::{Address, Card, Controller, Disk, Screen, Video};

/// A keyboard or pointer of the computer's that the machine gets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evdev {
    /// Its event device.
    pub path: String,
    /// Whether it takes all the others along, and both Ctrl keys at once
    /// bring them back.
    pub grabs: bool,
    /// Whether keys held down repeat.
    pub repeats: bool,
}

/// A folder of the computer's that the machine sees.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Folder {
    /// The folder.
    pub path: String,
    /// The name the machine mounts it by.
    pub tag: String,
    /// Whether it cannot be written.
    pub read_only: bool,
}

/// The machine's USB ports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UsbController {
    /// None.
    None,
    /// Some.
    Xhci(Option<Address>),
}

/// A device that a machine has or has not.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Extra {
    /// A TPM.
    Tpm,
    /// A tablet, so that its pointer is where the person's is.
    Tablet,
    /// Sound, through the viewer.
    Sound,
    /// What gives memory back.
    Balloon,
    /// The guest agent's channel.
    Agent,
    /// The viewer's channel, for the clipboard.
    Viewer,
    /// An IOMMU.
    Iommu,
}

/// The devices of a machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Devices {
    /// Ports and bridges.
    pub controllers: Vec<Controller>,
    /// Disks and CDs.
    pub disks: Vec<Disk>,
    /// The SCSI controller's place, when it has one.
    pub scsi: Option<Address>,
    /// Network cards.
    pub cards: Vec<Card>,
    /// Whether it has a vsock address, and which one when that is fixed.
    pub vsock: Option<(Option<u32>, Option<Address>)>,
    /// How its picture is shown.
    pub screen: Screen,
    /// What it draws with.
    pub video: Video,
    /// Keyboards and pointers of the computer's.
    pub evdev: Vec<Evdev>,
    /// PCI devices of the computer's.
    pub pci: Vec<HostPci>,
    /// USB devices of the computer's.
    pub usb: Vec<HostUsb>,
    /// Its USB ports.
    pub ports: UsbController,
    /// How many devices a viewer can hand it over SPICE.
    pub redirected: usize,
    /// Folders of the computer's.
    pub folders: Vec<Folder>,
    /// Memory that it shares with the computer, and how many MiB.
    pub shared: Option<(String, u64)>,
    /// What else it has.
    pub extras: Vec<Extra>,
    /// The places of its other PCI devices, by their element's name.
    pub places: Vec<(String, Address)>,
}

impl Devices {
    /// Whether it has `wanted`.
    #[must_use]
    pub fn has(&self, wanted: Extra) -> bool {
        self.extras.contains(&wanted)
    }
}
