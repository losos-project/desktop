//! Reading a `<disk>`.

use super::{Backing, Bus, Disk, Image, Place};
use crate::{
    Error, Result,
    arguments::Access,
    definition::{Address, Element},
};

impl Disk {
    /// Reads a `<disk>`, `index` being how many of its kind came before.
    ///
    /// # Errors
    /// It is kept or plugged in where nothing here can.
    pub fn read(disk: Element, index: usize) -> Result<Disk> {
        disk.only(&[
            "driver",
            "source",
            "target",
            "backingStore",
            "readonly",
            "boot",
            "serial",
            "encryption",
            "address",
            "alias",
            "shareable",
            "iotune",
            "blockio",
            "wwn",
            "vendor",
            "product",
        ])?;
        let cd = match disk.attribute("device") {
            Some("cdrom") => true,
            Some("disk") | None => false,
            Some(_) => return Err(disk.unsupported("device")),
        };
        let target = disk
            .child("target")
            .ok_or_else(|| Error::Definition("a disk has no <target>".to_owned()))?;
        let name = target.required("dev")?;
        let bus = match target.attribute("bus") {
            Some("virtio") => Bus::Virtio,
            None if name.starts_with("vd") => Bus::Virtio,
            Some("sata" | "ide") | None => Bus::Sata,
            Some("scsi") => Bus::Scsi,
            Some("usb") => Bus::Usb,
            Some(_) => return Err(target.unsupported("bus")),
        };
        let place = disk.child("source").map(Place::read).transpose()?.flatten();
        if place.is_none() && !cd {
            return Err(Error::Definition(format!("the disk {name} is nowhere")));
        }
        let driver = disk.child("driver");
        let says = |name: &str| driver.and_then(|driver| driver.attribute(name));
        let access = if cd || disk.child("readonly").is_some() {
            Access::Read
        } else if matches!(says("cache"), Some("none" | "directsync")) {
            Access::Direct
        } else {
            Access::Write
        };
        let encryption = disk.child("encryption");
        if encryption.is_some_and(|encryption| encryption.attribute("format") != Some("luks")) {
            return Err(Error::Unsupported(
                "a disk that is not encrypted with LUKS".to_owned(),
            ));
        }
        Ok(Disk {
            target: name.to_owned(),
            place,
            image: Image::read(says("type").unwrap_or("raw"))?,
            backing: Disk::read_backing(disk)?,
            cd,
            bus,
            unit: Disk::read_unit(disk, index)?,
            access,
            boot: disk
                .child("boot")
                .map(|boot| boot.small("order"))
                .transpose()?
                .flatten(),
            discard: says("discard") == Some("unmap"),
            serial: disk
                .child("serial")
                .and_then(Element::text)
                .map(str::to_owned),
            encrypted: encryption.is_some(),
            address: Address::of(disk)?,
        })
    }

    /// The plug on SATA, as its `<address type='drive'>` says.
    fn read_unit(disk: Element, index: usize) -> Result<u8> {
        let written = disk
            .each("address")
            .find(|address| address.attribute("type") == Some("drive"));
        if let Some(address) = written {
            // On IDE two disks share each of two cables.
            let bus: u8 = address.small("bus")?.unwrap_or_default();
            let unit: u8 = address.small("unit")?.unwrap_or_default();
            return Ok(bus.saturating_mul(2).saturating_add(unit));
        }
        u8::try_from(index).map_err(|_| Error::Unsupported("that many disks".to_owned()))
    }

    /// The layers under it, from `<backingStore>`s in each other.
    fn read_backing(disk: Element) -> Result<Vec<Backing>> {
        let mut layers = Vec::new();
        let mut at = disk.child("backingStore");
        while let Some(store) = at {
            let Some(place) = store
                .child("source")
                .map(Place::read)
                .transpose()?
                .flatten()
            else {
                break;
            };
            layers.push(Backing {
                place,
                image: Image::read(store.of("format", "type").unwrap_or("raw"))?,
            });
            at = store.child("backingStore");
        }
        Ok(layers)
    }
}
