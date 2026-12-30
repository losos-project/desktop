//! Where a device is on the machine's PCI Express bus. A machine that libvirt
//! kept has every device's place written down, and a guest such as Windows
//! takes one that moved for another device.

use crate::{Result, definition::Element};

/// A device's place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Address {
    bus: u8,
    slot: u8,
    function: u8,
    multifunction: bool,
}

impl Address {
    /// The bus, a controller's index.
    #[must_use]
    pub fn bus(self) -> u8 {
        self.bus
    }

    /// Its slot there.
    #[must_use]
    pub fn slot(self) -> u8 {
        self.slot
    }

    /// The function.
    #[must_use]
    pub fn function(self) -> u8 {
        self.function
    }

    /// Whether the slot's other functions are devices too.
    #[must_use]
    pub fn multifunction(self) -> bool {
        self.multifunction
    }
}

impl Address {
    /// The place `device`'s `<address>` gives it, when it gives one.
    ///
    /// # Errors
    /// It is no place.
    pub fn of(device: Element) -> Result<Option<Address>> {
        let Some(address) = device
            .each("address")
            .find(|address| address.attribute("type") == Some("pci"))
        else {
            return Ok(None);
        };
        Ok(Some(Address {
            bus: address.small("bus")?.unwrap_or_default(),
            slot: address.small("slot")?.unwrap_or_default(),
            function: address.small("function")?.unwrap_or_default(),
            multifunction: address.on("multifunction"),
        }))
    }
}

/// A port or bridge that is a bus of its own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Controller {
    index: u8,
    kind: Bridge,
    address: Option<Address>,
}

impl Controller {
    /// The number of its bus.
    #[must_use]
    pub fn index(&self) -> u8 {
        self.index
    }

    /// Its kind.
    #[must_use]
    pub fn kind(&self) -> Bridge {
        self.kind
    }

    /// Its place on its parent.
    #[must_use]
    pub fn address(&self) -> Option<Address> {
        self.address
    }
}

/// The kinds of [`Controller`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bridge {
    /// A port for one device.
    RootPort {
        /// Its numbers, by which the guest knows it.
        chassis: u8,
        /// The same.
        port: u8,
    },
    /// From PCI Express to PCI.
    ToPci,
    /// Another PCI bus.
    Pci {
        /// Its number, by which the guest knows it.
        chassis: u8,
    },
}

impl Controller {
    /// Reads a `<controller type='pci'>`; none for the board's own bus.
    ///
    /// # Errors
    /// It is of a kind nothing here makes.
    pub fn read(controller: Element) -> Result<Option<Controller>> {
        let index = controller.small("index")?.unwrap_or_default();
        let numbered = |name: &str, otherwise: u8| -> Result<u8> {
            match controller.child("target") {
                Some(target) => Ok(target.small(name)?.unwrap_or(otherwise)),
                None => Ok(otherwise),
            }
        };
        let kind = match controller.attribute("model") {
            Some("pcie-root" | "pci-root") | None => return Ok(None),
            Some("pcie-root-port") => Bridge::RootPort {
                chassis: numbered("chassis", index)?,
                port: numbered("port", 0)?,
            },
            Some("pcie-to-pci-bridge") => Bridge::ToPci,
            Some("pci-bridge") => Bridge::Pci {
                chassis: numbered("chassisNr", index)?,
            },
            Some(_) => return Err(controller.unsupported("model")),
        };
        Ok(Some(Controller {
            index,
            kind,
            address: Address::of(controller)?,
        }))
    }
}
