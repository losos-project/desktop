//! Network cards.

use crate::{
    Error, Result,
    definition::{Address, Element},
};

/// The card a machine sees.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CardModel {
    /// One made for virtual machines.
    Virtio,
    /// Intel's, which every system drives without help.
    E1000e,
    /// An older one of Intel's.
    E1000,
    /// Realtek's, older still.
    Rtl8139,
}

impl CardModel {
    /// QEMU's name for it.
    #[must_use]
    pub fn driver(self) -> &'static str {
        match self {
            CardModel::Virtio => "virtio-net-pci",
            CardModel::E1000e => "e1000e",
            CardModel::E1000 => "e1000",
            CardModel::Rtl8139 => "rtl8139",
        }
    }
}

/// A network card.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Card {
    mac: Option<String>,
    bridge: String,
    model: CardModel,
    boot: Option<u32>,
    address: Option<Address>,
}

impl Card {
    /// Its MAC address. `LosOS` gives one that has none.
    #[must_use]
    pub fn mac(&self) -> Option<&str> {
        self.mac.as_deref()
    }

    /// The bridge it is on.
    #[must_use]
    pub fn bridge(&self) -> &str {
        &self.bridge
    }

    /// What the machine sees.
    #[must_use]
    pub fn model(&self) -> CardModel {
        self.model
    }

    /// Its turn to be started from.
    #[must_use]
    pub fn boot(&self) -> Option<u32> {
        self.boot
    }

    /// Its place on the bus.
    #[must_use]
    pub fn address(&self) -> Option<Address> {
        self.address
    }
}

impl Card {
    /// The machines' network, libvirt's `default`.
    #[must_use]
    pub const fn default_bridge() -> &'static str {
        "virbr0"
    }

    /// Reads an `<interface>`.
    ///
    /// # Errors
    /// It is on no network there is, or of a model nothing here has.
    pub fn read(interface: Element) -> Result<Card> {
        interface.only(&[
            "mac",
            "source",
            "model",
            "target",
            "address",
            "alias",
            "boot",
            "driver",
            "link",
            "mtu",
            "bandwidth",
            "guest",
            "rom",
        ])?;
        let source = interface
            .child("source")
            .ok_or_else(|| Error::Definition("a network card is on no network".to_owned()))?;
        let bridge = match interface.attribute("type") {
            Some("network") if source.attribute("network") == Some("default") => {
                Card::default_bridge()
            }
            Some("network") => return Err(source.unsupported("network")),
            Some("bridge") => source.required("bridge")?,
            _ => return Err(interface.unsupported("type")),
        };
        let model = interface.child("model");
        let model = match model.and_then(|model| model.attribute("type")) {
            Some("virtio" | "virtio-non-transitional" | "virtio-transitional") => CardModel::Virtio,
            Some("e1000e") => CardModel::E1000e,
            Some("e1000") => CardModel::E1000,
            Some("rtl8139") | None => CardModel::Rtl8139,
            Some(other) => return Err(Error::Unsupported(format!("a network card {other}"))),
        };
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
        if bridge.is_empty() || bridge.len() > 15 || !bridge.bytes().all(plain) {
            return Err(Error::Name(bridge.to_owned()));
        }
        Ok(Card {
            mac: interface
                .of("mac", "address")
                .map(Card::read_mac)
                .transpose()?,
            bridge: bridge.to_owned(),
            model,
            boot: interface
                .child("boot")
                .map(|boot| boot.small("order"))
                .transpose()?
                .flatten(),
            address: Address::of(interface)?,
        })
    }

    /// A MAC address of one card alone, in lower case.
    fn read_mac(text: &str) -> Result<String> {
        let mac = text.to_ascii_lowercase();
        let bytes: Vec<u8> = mac
            .split(':')
            .filter(|byte| byte.len() == 2)
            .filter_map(|byte| u8::from_str_radix(byte, 16).ok())
            .collect();
        match bytes[..] {
            [first, _, _, _, _, _] if first & 1 == 0 && mac.len() == 17 => Ok(mac),
            _ => Err(Error::Name(text.to_owned())),
        }
    }
}
