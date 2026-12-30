//! Disks and CDs.

mod place;
mod reader;

pub use place::Place;

use crate::{Error, Result, arguments::Access, definition::Address};

/// How a disk's file is written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Image {
    /// Byte for byte.
    Raw,
    /// QEMU's own format.
    Qcow2,
}

impl Image {
    /// Reads a format's name.
    ///
    /// # Errors
    /// It is another format.
    pub fn read(name: &str) -> Result<Image> {
        match name {
            "raw" => Ok(Image::Raw),
            "qcow2" => Ok(Image::Qcow2),
            other => Err(Error::Unsupported(format!("a disk in the format {other}"))),
        }
    }

    /// QEMU's name for it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Image::Raw => "raw",
            Image::Qcow2 => "qcow2",
        }
    }
}

/// What a disk reads that it has not written itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Backing {
    place: Place,
    image: Image,
}

impl Backing {
    /// The disk at `place`, in the format `image`.
    #[must_use]
    pub fn new(place: Place, image: Image) -> Backing {
        Backing { place, image }
    }

    /// Where that is.
    #[must_use]
    pub fn place(&self) -> &Place {
        &self.place
    }

    /// Its format.
    #[must_use]
    pub fn image(&self) -> Image {
        self.image
    }
}

/// What a disk is plugged into.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bus {
    /// A device made for virtual machines.
    Virtio,
    /// SATA, or IDE on a board without it.
    Sata,
    /// SCSI.
    Scsi,
    /// USB.
    Usb,
}

/// A disk or a CD.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Disk {
    target: String,
    place: Option<Place>,
    image: Image,
    backing: Vec<Backing>,
    cd: bool,
    bus: Bus,
    unit: u8,
    access: Access,
    boot: Option<u32>,
    discard: bool,
    serial: Option<String>,
    encrypted: bool,
    address: Option<Address>,
}

impl Disk {
    /// The name its definition gives it, `vda` and the like.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Where it is kept. A CD drive may be empty.
    #[must_use]
    pub fn place(&self) -> Option<&Place> {
        self.place.as_ref()
    }

    /// Its format.
    #[must_use]
    pub fn image(&self) -> Image {
        self.image
    }

    /// What it is a layer over, the topmost first, as was written down when
    /// the disk was made. Never read from the disk itself, whose machine could
    /// name any file of the computer's there.
    #[must_use]
    pub fn backing(&self) -> &[Backing] {
        &self.backing
    }

    /// Whether it is a CD.
    #[must_use]
    pub fn cd(&self) -> bool {
        self.cd
    }

    /// What it is plugged into.
    #[must_use]
    pub fn bus(&self) -> Bus {
        self.bus
    }

    /// Which plug it is in, on SATA.
    #[must_use]
    pub fn unit(&self) -> u8 {
        self.unit
    }

    /// How its file is opened.
    #[must_use]
    pub fn access(&self) -> Access {
        self.access
    }

    /// Its turn to be started from.
    #[must_use]
    pub fn boot(&self) -> Option<u32> {
        self.boot
    }

    /// Whether what the machine frees leaves the file.
    #[must_use]
    pub fn discard(&self) -> bool {
        self.discard
    }

    /// The serial number the machine sees.
    #[must_use]
    pub fn serial(&self) -> Option<&str> {
        self.serial.as_deref()
    }

    /// Whether it is encrypted, with a key it is given when it starts.
    #[must_use]
    pub fn encrypted(&self) -> bool {
        self.encrypted
    }

    /// Its place on the bus.
    #[must_use]
    pub fn address(&self) -> Option<Address> {
        self.address
    }
}
