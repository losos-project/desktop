//! Disks and CDs.

use crate::{
    Error, Result,
    arguments::Access,
    definition::{Address, Element},
};

/// Where a disk is kept.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Place {
    /// A file among the machines' disks.
    Volume(String),
    /// Another file of the computer's.
    File(String),
    /// A disk of the computer's.
    Block(String),
}

impl Place {
    /// The folder with the machines' disks: libvirt's, which a computer that
    /// goes back to a version with libvirt expects them in.
    pub const VOLUMES: &'static str = "/var/lib/libvirt/images";

    /// Where it is among the computer's files.
    #[must_use]
    pub fn path(&self) -> String {
        match self {
            Place::Volume(name) => format!("{}/{name}", Place::VOLUMES),
            Place::File(path) | Place::Block(path) => path.clone(),
        }
    }

    /// Reads a `<source>`: a volume of the pool, a file or a device. A path
    /// straight into the volumes' folder is a volume.
    ///
    /// # Errors
    /// It is in another pool, or somewhere else altogether.
    pub fn read(source: Element) -> Result<Option<Place>> {
        if let Some(volume) = source.attribute("volume") {
            if source.attribute("pool") != Some("default") {
                return Err(source.unsupported("pool"));
            }
            return Place::volume(volume).map(Some);
        }
        if let Some(device) = source.attribute("dev") {
            return Place::whole(device).map(|path| Some(Place::Block(path)));
        }
        let Some(file) = source.attribute("file") else {
            return match source.0.attributes().next() {
                None => Ok(None),
                Some(other) => Err(source.unsupported(other.name())),
            };
        };
        Place::at(file).map(Some)
    }

    /// The file at `path`, which is a volume straight in the volumes' folder.
    ///
    /// # Errors
    /// It is no whole path.
    pub fn at(path: &str) -> Result<Place> {
        let name = path
            .strip_prefix(Place::VOLUMES)
            .and_then(|rest| rest.strip_prefix('/'))
            .filter(|name| !name.contains('/'));
        match name {
            Some(name) => Place::volume(name),
            None => Place::whole(path).map(Place::File),
        }
    }

    /// The volume called `name`.
    ///
    /// # Errors
    /// The name leads out of the volumes' folder.
    pub fn volume(name: &str) -> Result<Place> {
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\0', '\n']) {
            return Err(Error::Name(name.to_owned()));
        }
        Ok(Place::Volume(name.to_owned()))
    }

    fn whole(path: &str) -> Result<String> {
        if path.starts_with('/') && !path.contains(['\0', '\n']) {
            Ok(path.to_owned())
        } else {
            Err(Error::Name(path.to_owned()))
        }
    }
}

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
    /// Where that is.
    pub place: Place,
    /// Its format.
    pub image: Image,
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
    /// The name its definition gives it, `vda` and the like.
    pub target: String,
    /// Where it is kept. A CD drive may be empty.
    pub place: Option<Place>,
    /// Its format.
    pub image: Image,
    /// What it is a layer over, the topmost first, as was written down when
    /// the disk was made. Never read from the disk itself, whose machine could
    /// name any file of the computer's there.
    pub backing: Vec<Backing>,
    /// Whether it is a CD.
    pub cd: bool,
    /// What it is plugged into.
    pub bus: Bus,
    /// Which plug it is in, on SATA.
    pub unit: u8,
    /// How its file is opened.
    pub access: Access,
    /// Its turn to be started from.
    pub boot: Option<u32>,
    /// Whether what the machine frees leaves the file.
    pub discard: bool,
    /// The serial number the machine sees.
    pub serial: Option<String>,
    /// Whether it is encrypted, with a key it is given when it starts.
    pub encrypted: bool,
    /// Its place on the bus.
    pub address: Option<Address>,
}
