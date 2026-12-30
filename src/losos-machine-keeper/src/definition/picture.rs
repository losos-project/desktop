//! The screen: what the machine draws with, and how that is shown.

use crate::{
    Error, Result,
    definition::{Address, Element},
};

/// How what a machine draws is shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Screen {
    /// Not at all: its windows come another way, or a real screen is plugged
    /// into its own graphics card.
    None,
    /// In a viewer, which attaches over a socket in the file system. Never on
    /// a port of the network.
    Spice {
        /// Whether its picture is left as it is.
        uncompressed: bool,
    },
    /// Not at all, but drawn by the computer's graphics card.
    Card {
        /// The card's render node.
        node: String,
    },
}

impl Screen {
    /// Reads the `<graphics>` elements.
    ///
    /// # Errors
    /// One is of a kind nothing here shows.
    pub fn read(devices: Element) -> Result<Screen> {
        let mut screen = Screen::None;
        for graphics in devices.each("graphics") {
            screen = match graphics.attribute("type") {
                Some("spice") => Screen::Spice {
                    uncompressed: graphics.of("image", "compression") == Some("off"),
                },
                Some("egl-headless") => Screen::Card {
                    node: graphics
                        .of("gl", "rendernode")
                        .unwrap_or("/dev/dri/renderD128")
                        .to_owned(),
                },
                _ => return Err(graphics.unsupported("type")),
            };
        }
        Ok(screen)
    }
}

/// The graphics card the machine sees.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Video {
    /// None.
    None,
    /// One made for virtual machines.
    Virtio {
        /// Whether it draws in three dimensions.
        accelerated: bool,
        /// Its place on the bus.
        address: Option<Address>,
    },
    /// Another of QEMU's, by QEMU's name.
    Other {
        /// That name.
        driver: &'static str,
        /// Its place on the bus.
        address: Option<Address>,
    },
}

impl Video {
    /// Reads the `<video>` element.
    ///
    /// # Errors
    /// It is of a kind QEMU does not have.
    pub fn read(devices: Element) -> Result<Video> {
        let Some(video) = devices.child("video") else {
            return Ok(Video::None);
        };
        let model = video
            .child("model")
            .ok_or_else(|| Error::Definition("its <video> has no <model>".to_owned()))?;
        let address = Address::of(video)?;
        let driver = match model.attribute("type") {
            Some("none") => return Ok(Video::None),
            Some("virtio") => {
                return Ok(Video::Virtio {
                    accelerated: model
                        .child("acceleration")
                        .is_some_and(|acceleration| acceleration.on("accel3d")),
                    address,
                });
            }
            Some("vga") => "VGA",
            Some("qxl") => "qxl-vga",
            Some("bochs") => "bochs-display",
            Some("ramfb") => "ramfb",
            _ => return Err(model.unsupported("type")),
        };
        Ok(Video::Other { driver, address })
    }
}
