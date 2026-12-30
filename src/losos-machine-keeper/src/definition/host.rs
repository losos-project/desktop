//! Devices of the computer's that a machine is given.

use crate::{
    Error, Result,
    definition::{Address, Element},
};

/// A PCI device of the computer's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostPci {
    address: String,
    place: Option<Address>,
}

impl HostPci {
    /// Its address on the computer, `0000:01:00.0`.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Its place in the machine.
    #[must_use]
    pub fn place(&self) -> Option<Address> {
        self.place
    }
}

/// A USB device of the computer's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostUsb {
    kind: (u16, u16),
    optional: bool,
}

impl HostUsb {
    /// Its maker and model.
    #[must_use]
    pub fn kind(&self) -> (u16, u16) {
        self.kind
    }

    /// Whether the machine starts without it.
    #[must_use]
    pub fn optional(&self) -> bool {
        self.optional
    }
}

/// Either.
pub enum HostDevice {
    /// On PCI.
    Pci(HostPci),
    /// On USB.
    Usb(HostUsb),
}

impl HostDevice {
    /// Reads a `<hostdev>`.
    ///
    /// # Errors
    /// It is neither, or does not say which device it is.
    pub fn read(device: Element) -> Result<HostDevice> {
        let source = device
            .child("source")
            .ok_or_else(|| Error::Definition("a <hostdev> has no <source>".to_owned()))?;
        match device.attribute("type") {
            Some("pci") => {
                let address = source
                    .child("address")
                    .ok_or_else(|| Error::Definition("a PCI device has no address".to_owned()))?;
                let part = |name| address.small::<u16>(name).map(Option::unwrap_or_default);
                Ok(HostDevice::Pci(HostPci {
                    address: format!(
                        "{:04x}:{:02x}:{:02x}.{:x}",
                        part("domain")?,
                        part("bus")?,
                        part("slot")?,
                        part("function")?
                    ),
                    place: Address::of(device)?,
                }))
            }
            Some("usb") => {
                let id = |tag| match source.child(tag) {
                    Some(element) => element.small::<u16>("id"),
                    None => Ok(None),
                };
                let (Some(vendor), Some(product)) = (id("vendor")?, id("product")?) else {
                    return Err(Error::Unsupported(
                        "a USB device by its port rather than its maker and model".to_owned(),
                    ));
                };
                Ok(HostDevice::Usb(HostUsb {
                    kind: (vendor, product),
                    optional: source.attribute("startupPolicy") == Some("optional"),
                }))
            }
            _ => Err(device.unsupported("type")),
        }
    }
}
