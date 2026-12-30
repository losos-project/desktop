//! A machine as its definition describes it: libvirt's XML, as far as `LosOS`
//! runs what it asks for. Anything else in one is refused, by name.

mod board;
mod card;
mod clock;
mod cpu;
mod devices;
mod disk;
mod host;
mod parts;
mod pci;
mod picture;
mod reader;

pub use board::{Board, Firmware, Trait};
pub use card::{Card, CardModel};
pub use clock::Clock;
pub use cpu::{Cpu, Cpus};
pub use devices::{Devices, Evdev, Extra, Folder, UsbController};
pub use disk::{Backing, Bus, Disk, Image, Place};
pub use host::HostUsb;
pub use pci::{Address, Bridge, Controller};
pub use picture::{Screen, Video};
pub use reader::Element;

use roxmltree::Document;

use crate::{Error, Result, arguments::Arguments};

/// A machine as its definition describes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Definition {
    name: String,
    uuid: Option<String>,
    memory: u64,
    cpus: Cpus,
    cpu: Cpu,
    board: Board,
    clock: Clock,
    devices: Devices,
    person: Option<String>,
    service: bool,
}

impl Definition {
    /// Reads a definition.
    ///
    /// # Errors
    /// It does not parse, or asks for something `LosOS` does not do.
    pub fn read(xml: &str) -> Result<Definition> {
        if xml.contains(Arguments::mark()) {
            return Err(Error::Definition(
                "it has a character no text uses".to_owned(),
            ));
        }
        let document = Document::parse(xml)?;
        let domain = Element::root(&document);
        if domain.tag() != "domain" {
            return Err(Error::Definition("it is no <domain>".to_owned()));
        }
        domain.only(&[
            // Read below.
            "name",
            "uuid",
            "metadata",
            "memory",
            "vcpu",
            "os",
            "features",
            "cpu",
            "clock",
            "devices",
            // Said to people.
            "title",
            "description",
            // What libvirt writes down of its own accord, which changes
            // nothing here: how QEMU is confined, what it did not limit, and
            // that a machine turned off stays off.
            "currentMemory",
            "memoryBacking",
            "resource",
            "seclabel",
            "pm",
            "on_poweroff",
            "on_reboot",
            "on_crash",
            "iothreads",
            "sysinfo",
            "cputune",
            "numatune",
            "genid",
        ])?;
        let name = domain
            .child("name")
            .and_then(Element::text)
            .ok_or_else(|| Error::Definition("it has no <name>".to_owned()))?;
        let noted = |tag: &'static str| {
            domain
                .child("metadata")?
                .each("machine")
                .filter(|noted| noted.namespace() == Some(Definition::notes()))
                .find_map(|noted| noted.child(tag)?.text())
        };
        let devices = domain
            .child("devices")
            .ok_or_else(|| Error::Definition("it has no <devices>".to_owned()))?;
        Ok(Definition {
            name: name.to_owned(),
            uuid: domain
                .child("uuid")
                .and_then(Element::text)
                .map(str::to_owned),
            memory: Definition::read_memory(domain)?,
            cpus: Cpus::read(domain)?,
            cpu: Cpu::read(domain)?,
            board: Board::read(domain)?,
            clock: Clock::read(domain)?,
            devices: Devices::read(devices)?,
            person: noted("person").map(str::to_owned),
            service: noted("service") == Some("true"),
        })
    }

    /// The namespace of what `LosOS` notes on a machine.
    #[must_use]
    pub const fn notes() -> &'static str {
        "https://losos-project.github.io/xmlns/pm-machine/1"
    }

    /// Its memory in MiB, libvirt's unit being KiB when none is given.
    fn read_memory(domain: Element) -> Result<u64> {
        let memory = domain
            .child("memory")
            .ok_or_else(|| Error::Definition("it has no <memory>".to_owned()))?;
        let amount: u64 = memory
            .text()
            .and_then(|text| text.parse().ok())
            .ok_or_else(|| Error::Definition("its <memory> is no number".to_owned()))?;
        let bytes = match memory.attribute("unit").unwrap_or("KiB") {
            "b" | "bytes" => Some(amount),
            "k" | "KiB" => amount.checked_mul(1 << 10),
            "M" | "MiB" => amount.checked_mul(1 << 20),
            "G" | "GiB" => amount.checked_mul(1 << 30),
            _ => return Err(memory.unsupported("unit")),
        };
        match bytes.map(|bytes| bytes >> 20) {
            Some(mib) if mib > 0 => Ok(mib),
            _ => Err(Error::Definition(format!(
                "{amount} is no amount of memory"
            ))),
        }
    }

    /// Whether it has a disk that someone must bring the key of.
    pub fn is_locked(&self) -> bool {
        self.devices.disks().iter().any(Disk::encrypted)
    }
}
