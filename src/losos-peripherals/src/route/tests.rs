use super::*;
use crate::usb::Interface;

mod common;

fn device(interfaces: &[(u8, u8, u8)]) -> Device {
    Device {
        interfaces: interfaces
            .iter()
            .enumerate()
            .map(|(n, &(class, subclass, protocol))| Interface {
                number: n as u8,
                class,
                subclass,
                protocol,
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn a_keyboard_stays() {
    assert_eq!(route(&device(&[(3, 1, 1), (3, 0, 0)]), []), Route::Host);
}

#[test]
fn smart_card_readers_and_security_keys_stay() {
    assert_eq!(route(&device(&[(0x0b, 0, 0)]), []), Route::Host);
    // FIDO, a keyboard for one-time codes, and a smart card.
    let yubikey = device(&[(3, 0, 0), (3, 1, 1), (0x0b, 0, 0)]);
    assert_eq!(route(&yubikey, []), Route::Host);
    assert_eq!(
        route(&yubikey, ["kernel/drivers/hid/usbhid/usbhid.ko.xz"]),
        Route::Host
    );
}

#[test]
fn a_headset_is_sound_not_a_keyboard() {
    let d = device(&[(1, 1, 0), (1, 2, 0), (3, 0, 0)]);
    assert_eq!(
        route(
            &d,
            [
                "kernel/drivers/hid/usbhid/usbhid.ko.xz",
                "kernel/sound/usb/snd-usb-audio.ko.xz"
            ]
        ),
        Route::Audio
    );
}

#[test]
fn a_vendor_specific_game_pad_stays() {
    let d = device(&[(0xff, 0x5d, 0x01)]);
    assert_eq!(
        route(&d, ["kernel/drivers/input/joystick/xpad.ko.xz"]),
        Route::Host
    );
}

#[test]
fn a_vendor_specific_dongle_goes_by_its_driver() {
    let d = device(&[(0xff, 0xff, 0xff)]);
    assert_eq!(route(&d, []), Route::Other);
    assert_eq!(
        route(
            &d,
            ["kernel/drivers/net/wireless/mediatek/mt76/mt76x2/mt76x2u.ko.xz"]
        ),
        Route::Network
    );
    assert_eq!(
        route(&d, ["kernel/drivers/bluetooth/btusb.ko.xz"]),
        Route::Bluetooth
    );
}

#[test]
fn a_modem_with_a_driver_cd_is_a_network_card() {
    let d = device(&[(8, 6, 0x50), (2, 2, 0)]);
    assert_eq!(
        route(
            &d,
            [
                "kernel/drivers/usb/storage/usb-storage.ko.xz",
                "kernel/drivers/net/usb/cdc_ether.ko.xz"
            ]
        ),
        Route::Network
    );
}

#[test]
fn classes_decide_without_drivers() {
    assert_eq!(route(&device(&[(0xe0, 1, 1)]), []), Route::Bluetooth);
    assert_eq!(route(&device(&[(8, 6, 0x50)]), []), Route::Storage);
    assert_eq!(route(&device(&[(6, 1, 1)]), []), Route::Storage);
    assert_eq!(
        route(&device(&[(0x0e, 1, 0), (0x0e, 2, 0)]), []),
        Route::Camera
    );
    assert_eq!(route(&device(&[(7, 1, 2)]), []), Route::Printer);
    assert_eq!(route(&device(&[(0xff, 0, 0)]), []), Route::Other);
    assert_eq!(route(&device(&[]), []), Route::Other);
}

#[test]
fn a_hub_is_a_hub() {
    let d = Device {
        class: 9,
        ..device(&[(9, 0, 0)])
    };
    assert_eq!(route(&d, []), Route::Hub);
}

#[test]
fn a_printer_with_a_card_slot_is_a_printer() {
    let mfp = device(&[(7, 1, 2), (8, 6, 0x50), (0xff, 0xff, 0xff)]);
    assert_eq!(route(&mfp, []), Route::Printer);
    assert_eq!(
        route(
            &mfp,
            [
                "kernel/drivers/usb/storage/usb-storage.ko.xz",
                "kernel/drivers/usb/class/usblp.ko.xz"
            ]
        ),
        Route::Printer
    );
}

#[test]
fn a_hub_with_something_else_in_it_is_not_the_hosts() {
    let hid = "kernel/drivers/hid/usbhid/usbhid.ko.xz";
    let d = Device {
        class: 9,
        ..device(&[(3, 0, 0)])
    };
    assert_eq!(route(&d, [hid]), Route::Other);
    assert_eq!(route(&d, []), Route::Other);
    // Nor is one whose interfaces cannot be read.
    let d = Device {
        class: 9,
        ..device(&[])
    };
    assert_eq!(route(&d, []), Route::Other);
}

#[test]
fn a_keyboard_with_a_driver_of_another_kind_in_it_is_not_the_hosts() {
    let hid = "kernel/drivers/hid/usbhid/usbhid.ko.xz";
    for (interface, driver) in [
        (
            (0xff, 0xff, 0xff),
            "kernel/drivers/usb/serial/ftdi_sio.ko.xz",
        ),
        ((0xfe, 3, 1), "kernel/drivers/usb/class/usbtmc.ko.xz"),
        ((0xff, 0, 0), "kernel/drivers/gpu/drm/udl/udl.ko.xz"),
        ((0x0b, 0, 0), "kernel/drivers/nfc/pn533/pn533_usb.ko.xz"),
        ((3, 0, 0), "kernel/drivers/usb/misc/iowarrior.ko.xz"),
    ] {
        let d = device(&[(3, 1, 1), interface]);
        assert_eq!(route(&d, [hid, driver]), Route::Other, "{driver}");
        assert_eq!(route(&d, [driver, hid]), Route::Other, "{driver}");
    }
    // What it is besides still says more than a driver nobody listed.
    let modem = device(&[(3, 0, 0), (2, 2, 1), (0x0a, 0, 0)]);
    let acm = "kernel/drivers/usb/class/cdc-acm.ko.xz";
    assert_eq!(route(&modem, [hid, acm]), Route::Network);
}
