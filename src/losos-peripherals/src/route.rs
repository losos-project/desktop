//! Where a device goes.
//!
//! By the drivers that would claim it, which modprobe names from its
//! interfaces' modaliases, and where those live in the kernel's tree: a
//! driver under drivers/net drives a network card, wherever the device's
//! own descriptors file it. Many Wi-Fi dongles, Ethernet adapters and
//! Bluetooth radios say only "vendor specific", and only the drivers'
//! ID tables know them. Class codes decide only what no driver claims.

use serde::{Deserialize, Serialize};

use crate::usb::{Device, Interface};

/// A device's destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Route {
    /// A hub: the host configures it so what is behind it enumerates, and
    /// routes those one by one.
    Hub,
    /// Keyboards, mice, game controllers, security keys and smart card
    /// readers, which the host keeps so sign-in, the desktop and eID cards
    /// work: nothing in them has a driver but HID's and input's. Many have
    /// an interface no driver takes, for their maker's own program.
    Host,
    /// Network cards: the network machine.
    Network,
    /// Bluetooth radios: the Bluetooth machine.
    Bluetooth,
    /// Drives, card readers and phones: the files machine, which mounts
    /// them and gives the host their files.
    Storage,
    /// Printers, and the card slots and scanners of a printer that has
    /// them: a disposable machine of their own.
    Printer,
    /// Cameras: a disposable machine of their own.
    Camera,
    /// Sound cards and headsets: a disposable machine of their own.
    Audio,
    /// Anything else: a disposable machine of its own.
    Other,
}

impl Route {
    /// Whether a device on this route gets a disposable machine made for
    /// it, rather than going to one that is always there.
    #[must_use]
    pub fn disposable(self) -> bool {
        matches!(
            self,
            Route::Printer | Route::Camera | Route::Audio | Route::Other
        )
    }
}

const CLASS_HUB: u8 = 0x09;
const CLASS_AUDIO: u8 = 0x01;
const CLASS_COMM: u8 = 0x02;
const CLASS_HID: u8 = 0x03;
const CLASS_IMAGE: u8 = 0x06;
const CLASS_PRINTER: u8 = 0x07;
const CLASS_SMART_CARD: u8 = 0x0b;
const CLASS_STORAGE: u8 = 0x08;
const CLASS_CDC_DATA: u8 = 0x0a;
const CLASS_VIDEO: u8 = 0x0e;
const CLASS_WIRELESS: u8 = 0xe0;

/// Decides from the device and the kernel-tree paths of the modules that
/// would drive its interfaces, such as `kernel/drivers/net/usb/r8152.ko.xz`.
///
/// One device can be several things: a headset is sound and HID (its
/// volume buttons), a modem is a network card and a CD of its drivers, a
/// printer often has a card slot. The first of network, Bluetooth,
/// printer, storage, camera and sound wins, since each is what the device
/// is for; input (HID, and the joystick drivers that take vendor-specific
/// game pads) decides only when it is all there is.
pub fn route<'a>(device: &Device, modules: impl IntoIterator<Item = &'a str>) -> Route {
    // A hub is only a hub: a device that has a hub interface among others
    // (storage, a network card) is what the others make it, not a port the
    // host may configure whole. It is not the host's either, whose hub
    // driver goes by the device's class alone.
    let hub = |i: &Interface| i.class == CLASS_HUB;
    if !device.interfaces.is_empty() && device.interfaces.iter().all(hub) {
        return Route::Hub;
    }
    let mut kept = if device.is_hub() {
        Route::Other
    } else {
        Route::Host
    };
    let mut by_driver = None;
    for path in modules {
        let found = if path.contains("/drivers/net/") {
            Route::Network
        } else if path.contains("/drivers/bluetooth/") {
            Route::Bluetooth
        } else if path.contains("/drivers/usb/class/usblp") {
            Route::Printer
        } else if path.contains("/drivers/usb/storage/") {
            Route::Storage
        } else if path.contains("/drivers/media/") {
            Route::Camera
        } else if path.contains("/sound/") {
            Route::Audio
        } else if path.contains("/drivers/hid/") || path.contains("/drivers/input/") {
            Route::Host
        } else {
            // A driver of some other kind, which the host does not run for
            // a keyboard any more than for the device it is meant for. One
            // built into the kernel has no path. The one that charges
            // iPhones is named for all that Apple makes, its keyboards too,
            // and takes only products 12xx.
            let iphones = path.contains("/apple-mfi-fastcharge.") && device.product >> 8 != 0x12;
            if path.contains('/') && !iphones {
                kept = Route::Other;
            }
            continue;
        };
        by_driver = Some(by_driver.map_or(found, |r: Route| first(r, found)));
    }
    // Input drivers are the host's own, but only for a device that is
    // nothing else: one interface of another kind (a still-image camera, a
    // network card) is routed by that kind, whatever else the device has.
    let mixed = || {
        device.interfaces.iter().any(|i| {
            matches!(
                i.class,
                CLASS_AUDIO
                    | CLASS_COMM
                    | CLASS_CDC_DATA
                    | CLASS_PRINTER
                    | CLASS_STORAGE
                    | CLASS_IMAGE
                    | CLASS_VIDEO
                    | CLASS_WIRELESS
            )
        })
    };
    match by_driver {
        Some(Route::Host) if !mixed() => return kept,
        None | Some(Route::Host) => {}
        Some(r) => return r,
    }
    let classes = || {
        device
            .interfaces
            .iter()
            .map(|i| (i.class, i.subclass, i.protocol))
    };
    let has = |class: u8| classes().any(|(c, _, _)| c == class);
    if classes().any(|c| c == (CLASS_WIRELESS, 0x01, 0x01)) {
        Route::Bluetooth
    } else if has(CLASS_COMM) || has(CLASS_CDC_DATA) {
        Route::Network
    } else if has(CLASS_PRINTER) {
        Route::Printer
    } else if has(CLASS_STORAGE) || has(CLASS_IMAGE) {
        // Still-image devices are cameras and phones speaking PTP or MTP:
        // their photos and files, which the files machine reads.
        Route::Storage
    } else if has(CLASS_VIDEO) {
        Route::Camera
    } else if has(CLASS_AUDIO) {
        Route::Audio
    } else if !device.interfaces.is_empty()
        && classes().all(|(c, _, _)| c == CLASS_HID || c == CLASS_SMART_CARD)
    {
        // A smart card reader has no kernel driver: the host's pcscd
        // drives it. A security key such as a YubiKey is often HID and a
        // smart card at once.
        kept
    } else {
        Route::Other
    }
}

/// Of two routes a device's drivers point at, the one it is for.
fn first(a: Route, b: Route) -> Route {
    let rank = |r| match r {
        Route::Network => 0,
        Route::Bluetooth => 1,
        Route::Printer => 2,
        Route::Storage => 3,
        Route::Camera => 4,
        Route::Audio => 5,
        Route::Host => 6,
        Route::Hub | Route::Other => 7,
    };
    if rank(b) < rank(a) {
        b
    } else {
        a
    }
}

#[cfg(test)]
mod tests;
