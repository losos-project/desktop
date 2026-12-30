//! The devices of a machine.

mod parts;
mod reader;

use super::host::{HostPci, HostUsb};
use crate::definition::{Address, Card, Controller, Disk, Screen, Video};

/// A keyboard or pointer of the computer's that the machine gets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evdev {
    path: String,
    grabs: bool,
    repeats: bool,
}

impl Evdev {
    /// Its event device.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether it takes all the others along, and both Ctrl keys at once
    /// bring them back.
    #[must_use]
    pub fn grabs(&self) -> bool {
        self.grabs
    }

    /// Whether keys held down repeat.
    #[must_use]
    pub fn repeats(&self) -> bool {
        self.repeats
    }
}

/// A folder of the computer's that the machine sees.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Folder {
    path: String,
    tag: String,
    read_only: bool,
}

impl Folder {
    /// The folder.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The name the machine mounts it by.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Whether it cannot be written.
    #[must_use]
    pub fn read_only(&self) -> bool {
        self.read_only
    }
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
    controllers: Vec<Controller>,
    disks: Vec<Disk>,
    scsi: Option<Address>,
    cards: Vec<Card>,
    vsock: Option<(Option<u32>, Option<Address>)>,
    screen: Screen,
    video: Video,
    evdev: Vec<Evdev>,
    pci: Vec<HostPci>,
    usb: Vec<HostUsb>,
    ports: UsbController,
    redirected: usize,
    folders: Vec<Folder>,
    shared: Option<(String, u64)>,
    extras: Vec<Extra>,
    places: Vec<(String, Address)>,
}

impl Devices {
    /// Whether it has `wanted`.
    #[must_use]
    pub fn has(&self, wanted: Extra) -> bool {
        self.extras.contains(&wanted)
    }
}
