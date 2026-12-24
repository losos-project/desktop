//! Devices people have, by descriptors laid out as theirs are, and the
//! modules Linux names for them: each has to go on going where it does.

use super::*;
use crate::descriptors::Descriptors;

const HID: &str = "kernel/drivers/hid/usbhid/usbhid.ko.xz";
const BOOT_KEYBOARD: &str = "kernel/drivers/hid/usbhid/usbkbd.ko.xz";
const XPAD: &str = "kernel/drivers/input/joystick/xpad.ko.xz";
const SOUND: &str = "kernel/sound/usb/snd-usb-audio.ko.xz";
/// Named for whatever Apple made, though it only charges iPhones and iPads.
const APPLE_CHARGING: &str = "kernel/drivers/usb/misc/apple-mfi-fastcharge.ko.xz";
/// What modinfo calls a module that is built into the kernel.
const BUILT_IN: &str = "(builtin)";

/// One of them, and where it goes.
struct Known {
    name: &'static str,
    descriptors: &'static [&'static [u8]],
    modules: &'static [&'static str],
    route: Route,
}

impl Known {
    /// A device descriptor: USB 2.0, one configuration.
    const fn device(class: u8, vendor: u16, product: u16) -> [u8; 18] {
        let ([v0, v1], [p0, p1]) = (vendor.to_le_bytes(), product.to_le_bytes());
        [
            18, 1, 0, 2, class, class, class, 64, v0, v1, p0, p1, 0, 1, 1, 2, 3, 1,
        ]
    }

    /// A HID interface, its HID descriptor and its one endpoint.
    const fn hid(number: u8, subclass: u8, protocol: u8) -> [u8; 25] {
        let (kind, by, to) = (subclass, protocol, 0x81 + number);
        [
            9, 4, number, 0, 1, 3, kind, by, 0, 9, 0x21, 0x11, 1, 0, 1, 0x22, 59, 0, 7, 5, to, 3,
            8, 0, 8,
        ]
    }
}

const KNOWN: &[Known] = &[
    Known {
        name: "QEMU's keyboard, one boot interface",
        descriptors: &[
            &Known::device(0, 0x0627, 0x0001),
            &[9, 2, 34, 0, 1, 1, 8, 0xa0, 50],
            &Known::hid(0, 1, 1),
        ],
        modules: &[HID, BOOT_KEYBOARD],
        route: Route::Host,
    },
    Known {
        name: "Logitech's Unifying receiver",
        descriptors: &[
            &Known::device(0, 0x046d, 0xc52b),
            &[9, 2, 84, 0, 3, 1, 4, 0xa0, 49],
            &Known::hid(0, 1, 1),
            &Known::hid(1, 1, 2),
            &Known::hid(2, 0, 0),
        ],
        modules: &[HID, BOOT_KEYBOARD, HID, HID],
        route: Route::Host,
    },
    Known {
        name: "a gaming keyboard with an interface for its maker's program",
        descriptors: &[
            &Known::device(0, 0x1b1c, 0x1b2d),
            &[9, 2, 82, 0, 3, 1, 0, 0xa0, 250],
            &Known::hid(0, 1, 1),
            &Known::hid(1, 0, 0),
            &[9, 4, 2, 0, 2, 0xff, 0, 0, 0],
            &[7, 5, 0x83, 3, 64, 0, 1],
            &[7, 5, 0x04, 3, 64, 0, 1],
        ],
        modules: &[HID, BOOT_KEYBOARD, HID],
        route: Route::Host,
    },
    Known {
        name: "Apple's Magic Keyboard on its cable",
        descriptors: &[
            &Known::device(0, 0x05ac, 0x0267),
            &[9, 2, 59, 0, 2, 1, 0, 0xa0, 250],
            &Known::hid(0, 0, 0),
            &Known::hid(1, 1, 1),
        ],
        modules: &[APPLE_CHARGING, HID, APPLE_CHARGING, HID, BOOT_KEYBOARD],
        route: Route::Host,
    },
    Known {
        name: "a keyboard, on a kernel with the HID driver built in",
        descriptors: &[
            &Known::device(0, 0x413c, 0x2107),
            &[9, 2, 34, 0, 1, 1, 0, 0xa0, 50],
            &Known::hid(0, 1, 1),
        ],
        modules: &[BUILT_IN],
        route: Route::Host,
    },
    Known {
        name: "an Xbox 360 pad",
        descriptors: &[
            &Known::device(0xff, 0x045e, 0x028e),
            &[9, 2, 0x99, 0, 4, 1, 0, 0xa0, 250],
            // The sticks and buttons.
            &[9, 4, 0, 0, 2, 0xff, 0x5d, 1, 0],
            &[
                17, 0x21, 0, 1, 1, 0x25, 0x81, 0x14, 0, 0, 0, 0, 0x13, 1, 8, 0, 0,
            ],
            &[7, 5, 0x81, 3, 32, 0, 4],
            &[7, 5, 0x01, 3, 32, 0, 8],
            // The headset plugged into it.
            &[9, 4, 1, 0, 4, 0xff, 0x5d, 3, 0],
            &[
                27, 0x21, 0, 1, 1, 1, 0x82, 0x40, 1, 2, 0x20, 0x16, 0x83, 0, 0, 0, 0, 0, 0, 0x16,
                3, 0, 0, 0, 0, 0, 0,
            ],
            &[7, 5, 0x82, 3, 32, 0, 2],
            &[7, 5, 0x02, 3, 32, 0, 4],
            &[7, 5, 0x83, 3, 32, 0, 64],
            &[7, 5, 0x03, 3, 32, 0, 16],
            // Expansion, and what proves it genuine.
            &[9, 4, 2, 0, 1, 0xff, 0x5d, 2, 0],
            &[9, 0x21, 0, 1, 1, 0x22, 0x84, 7, 0],
            &[7, 5, 0x84, 3, 32, 0, 16],
            &[9, 4, 3, 0, 0, 0xff, 0xfd, 0x13, 4],
            &[6, 0x41, 0, 1, 1, 3],
        ],
        modules: &[XPAD],
        route: Route::Host,
    },
    Known {
        name: "a YubiKey 5: one-time codes, FIDO and a smart card",
        descriptors: &[
            &Known::device(0, 0x1050, 0x0407),
            &[9, 2, 150, 0, 3, 1, 0, 0x80, 15],
            &Known::hid(0, 1, 1),
            &[9, 4, 1, 0, 2, 3, 0, 0, 0],
            &[9, 0x21, 0x10, 0x01, 0, 1, 0x22, 34, 0],
            &[7, 5, 0x04, 3, 64, 0, 2],
            &[7, 5, 0x84, 3, 64, 0, 2],
            &[9, 4, 2, 0, 3, 0x0b, 0, 0, 0],
            &[
                54, 0x21, 0x10, 0x01, 0, 7, 2, 0, 0, 0, 0xa0, 0x0f, 0, 0, 0xa0, 0x0f, 0, 0, 0, 0,
                0xb0, 4, 0, 0, 0xb0, 4, 0, 0, 0, 0x0c, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xfe, 0, 4, 0,
                0, 0x0c, 0, 0, 0xff, 0xff, 0, 0, 0, 1,
            ],
            &[7, 5, 0x02, 2, 64, 0, 0],
            &[7, 5, 0x82, 2, 64, 0, 0],
            &[7, 5, 0x83, 3, 8, 0, 32],
        ],
        modules: &[HID, BOOT_KEYBOARD, HID],
        route: Route::Host,
    },
    Known {
        name: "a headset with volume buttons",
        descriptors: &[
            &Known::device(0, 0x0d8c, 0x0014),
            &[9, 2, 61, 0, 3, 1, 0, 0x80, 50],
            &[9, 4, 0, 0, 0, 1, 1, 0, 0],
            &[9, 4, 1, 0, 0, 1, 2, 0, 0],
            &[9, 4, 1, 1, 1, 1, 2, 0, 0],
            &Known::hid(2, 0, 0),
        ],
        modules: &[SOUND, SOUND, HID],
        route: Route::Audio,
    },
];

#[test]
fn devices_people_have_go_where_they_went() {
    for known in KNOWN {
        let raw = known.descriptors.concat();
        let length = u16::from_le_bytes([raw[20], raw[21]]);
        assert_eq!(raw.len(), 18 + usize::from(length), "{}", known.name);
        let read = Descriptors::parse(&raw, None).unwrap();
        let device = Device {
            class: read.class,
            product: u16::from_le_bytes([raw[10], raw[11]]),
            interfaces: read.interfaces,
            ..Device::default()
        };
        let modules = known.modules.iter().copied();
        assert_eq!(route(&device, modules), known.route, "{}", known.name);
    }
}
