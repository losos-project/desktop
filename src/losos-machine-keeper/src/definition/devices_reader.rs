//! Reading `<devices>`.

use super::host::HostDevice;
use crate::{
    Error, Result,
    definition::{
        Address, Card, Controller, Devices, Disk, Element, Evdev, Extra, Folder, Screen,
        UsbController, Video,
    },
};

impl Devices {
    /// Reads `<devices>`.
    ///
    /// # Errors
    /// One of them is nothing `LosOS` gives a machine.
    pub fn read(devices: Element) -> Result<Devices> {
        let mut read = Devices {
            controllers: Vec::new(),
            disks: Vec::new(),
            scsi: None,
            cards: Vec::new(),
            vsock: None,
            screen: Screen::read(devices)?,
            video: Video::read(devices)?,
            evdev: Vec::new(),
            pci: Vec::new(),
            usb: Vec::new(),
            ports: UsbController::None,
            redirected: 0,
            folders: Vec::new(),
            shared: None,
            extras: Vec::new(),
            places: Vec::new(),
        };
        for device in devices.all() {
            read.add(device)?;
        }
        Ok(read)
    }

    fn add(&mut self, device: Element) -> Result<()> {
        match device.tag() {
            "disk" => self.disks.push(Disk::read(device, self.disks.len())?),
            "interface" => self.cards.push(Card::read(device)?),
            "controller" => self.controller(device)?,
            "hostdev" => match HostDevice::read(device)? {
                HostDevice::Pci(pci) => self.pci.push(pci),
                HostDevice::Usb(usb) => self.usb.push(usb),
            },
            "filesystem" => self.folders.push(Devices::folder(device)?),
            "input" => self.input(device)?,
            "channel" => self.channel(device)?,
            "vsock" => {
                let cid = device.child("cid");
                let fixed = cid.filter(|cid| !cid.on("auto"));
                let fixed = fixed.map(|cid| cid.small("address")).transpose()?.flatten();
                self.vsock = Some((fixed, Address::of(device)?));
            }
            "tpm" => {
                if device.of("backend", "type") != Some("emulator") {
                    return Err(Error::Unsupported("the computer's own TPM".to_owned()));
                }
                self.extras.push(Extra::Tpm);
            }
            "shmem" => {
                let size = device.child("size").and_then(Element::text);
                let name = device.required("name")?;
                if name.starts_with('.') || name.contains('/') {
                    return Err(Error::Name(name.to_owned()));
                }
                self.shared = Some((
                    name.to_owned(),
                    size.and_then(|size| size.parse().ok()).unwrap_or(4),
                ));
            }
            "memballoon" if device.attribute("model") != Some("none") => {
                self.extras.push(Extra::Balloon);
            }
            "sound" => self.extras.push(Extra::Sound),
            "iommu" => self.extras.push(Extra::Iommu),
            "redirdev" => self.redirected += 1,
            // Read as a whole, or there in every machine: its console, which
            // goes to the journal, randomness, and what the board has.
            "graphics" | "video" | "emulator" | "serial" | "console" | "rng" | "watchdog"
            | "audio" | "panic" | "memballoon" => {}
            other => return Err(Error::Unsupported(format!("the device <{other}>"))),
        }
        if ["memballoon", "sound", "rng", "shmem"].contains(&device.tag())
            && let Some(address) = Address::of(device)?
        {
            self.places.push((device.tag().to_owned(), address));
        }
        Ok(())
    }

    fn controller(&mut self, controller: Element) -> Result<()> {
        match controller.attribute("type") {
            Some("pci") => self.controllers.extend(Controller::read(controller)?),
            Some("usb") => {
                // The older kinds are several devices for the same ports.
                if self.ports == UsbController::None
                    && controller.attribute("model") != Some("none")
                {
                    self.ports = UsbController::Xhci(Address::of(controller)?);
                }
            }
            Some("scsi") => self.scsi = Address::of(controller)?,
            Some("virtio-serial") => {
                if let Some(address) = Address::of(controller)? {
                    self.places.push(("channel".to_owned(), address));
                }
            }
            // On the board.
            Some("sata" | "ide" | "fdc" | "ccid") => {}
            _ => return Err(controller.unsupported("type")),
        }
        Ok(())
    }

    fn input(&mut self, input: Element) -> Result<()> {
        match input.attribute("type") {
            Some("tablet") => self.extras.push(Extra::Tablet),
            // Every board has both.
            Some("mouse" | "keyboard") => {}
            Some("evdev") => {
                let source = input
                    .child("source")
                    .ok_or_else(|| Error::Definition("an <input> has no <source>".to_owned()))?;
                self.evdev.push(Evdev {
                    path: source.required("dev")?.to_owned(),
                    grabs: source.attribute("grab") == Some("all"),
                    repeats: source.on("repeat"),
                });
            }
            _ => return Err(input.unsupported("type")),
        }
        Ok(())
    }

    fn channel(&mut self, channel: Element) -> Result<()> {
        match channel.of("target", "name") {
            Some("org.qemu.guest_agent.0") => self.extras.push(Extra::Agent),
            Some("com.redhat.spice.0") => self.extras.push(Extra::Viewer),
            // libvirt-manager's own additions, which nothing here asks for.
            Some("org.spice-space.webdav.0" | "org.libguestfs.channel.0") => {}
            _ => return Err(channel.unsupported("type")),
        }
        Ok(())
    }

    fn folder(folder: Element) -> Result<Folder> {
        if folder.of("driver", "type") == Some("virtiofs") {
            return Err(Error::Unsupported("a folder over virtiofs".to_owned()));
        }
        let missing = || Error::Definition("a <filesystem> has no folder or name".to_owned());
        Ok(Folder {
            path: folder.of("source", "dir").ok_or_else(missing)?.to_owned(),
            tag: folder.of("target", "dir").ok_or_else(missing)?.to_owned(),
            read_only: folder.child("readonly").is_some(),
        })
    }
}
