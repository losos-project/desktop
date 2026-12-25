//! Descriptors as devices write them, well and badly, and where the router
//! sends what they come from.

use super::Descriptors;
use crate::route::{route, Route};
use crate::usb::{Device, Interface};

/// The classes used here, with the subclass and protocol of each.
const KEYBOARD: [u8; 3] = [3, 1, 1];
const STORAGE: [u8; 3] = [8, 6, 0x50];

/// `descriptors` of a device with `count` configurations, `rest` after its
/// device descriptor.
fn device(count: u8, rest: &[Vec<u8>]) -> Vec<u8> {
    let mut raw = vec![
        18, 1, 0, 2, 0, 0, 0, 64, 0x81, 7, 0x81, 0x55, 0, 1, 1, 2, 3, count,
    ];
    raw.extend(rest.concat());
    raw
}

/// A configuration descriptor saying it is `total` bytes in all.
fn configuration(value: u8, total: u8) -> Vec<u8> {
    vec![9, 2, total, 0, 1, value, 0, 0x80, 50]
}

fn interface(number: u8, alternate: u8, [class, subclass, protocol]: [u8; 3]) -> Vec<u8> {
    vec![9, 4, number, alternate, 0, class, subclass, protocol, 0]
}

/// The class of each interface `raw` parses to, by number.
fn classes(raw: &[u8]) -> Vec<(u8, u8)> {
    let parsed = Descriptors::parse(raw, None).unwrap();
    parsed
        .interfaces
        .iter()
        .map(|i| (i.number, i.class))
        .collect()
}

fn routed(raw: &[u8]) -> Route {
    let device = Device {
        interfaces: Descriptors::parse(raw, None).unwrap().interfaces,
        ..Default::default()
    };
    route(&device, ["kernel/drivers/hid/usbhid/usbhid.ko.xz"])
}

#[test]
fn a_flash_drive() {
    let endpoint = vec![7, 5, 0x81, 2, 0, 2, 0];
    let raw = device(
        1,
        &[configuration(1, 25), interface(0, 0, STORAGE), endpoint],
    );
    let parsed = Descriptors::parse(&raw, None).unwrap();
    assert_eq!(parsed.configuration, 1);
    let drive = Interface {
        number: 0,
        class: 8,
        subclass: 6,
        protocol: 0x50,
    };
    assert_eq!(parsed.interfaces, [drive]);
}

#[test]
fn a_zero_length_descriptor_ends_the_walk() {
    let mut raw = device(1, &[configuration(1, 18), interface(0, 0, STORAGE)]);
    raw[27] = 0;
    assert!(classes(&raw).is_empty());
}

#[test]
fn an_interface_without_setting_0_counts_at_its_first() {
    let raw = device(
        1,
        &[
            configuration(1, 36),
            interface(0, 0, KEYBOARD),
            interface(1, 1, STORAGE),
            interface(1, 2, KEYBOARD),
        ],
    );
    assert_eq!(classes(&raw), [(0, 3), (1, 8)]);
    assert_eq!(routed(&raw), Route::Storage);
}

#[test]
fn setting_0_counts_wherever_it_comes() {
    let raw = device(
        1,
        &[
            configuration(1, 27),
            interface(0, 1, KEYBOARD),
            interface(0, 0, STORAGE),
        ],
    );
    assert_eq!(classes(&raw), [(0, 3), (0, 8)]);
    assert_eq!(routed(&raw), Route::Storage);
}

#[test]
fn a_camera_or_sound_card_keeps_one_entry_for_each_interface() {
    let raw = device(
        1,
        &[
            configuration(1, 36),
            interface(0, 0, [1, 1, 0]),
            interface(1, 0, [1, 2, 0]),
            interface(1, 1, [1, 2, 0]),
        ],
    );
    assert_eq!(classes(&raw), [(0, 1), (1, 1)]);
}

#[test]
fn only_the_first_configuration_counts() {
    let raw = device(
        2,
        &[
            configuration(1, 18),
            interface(0, 0, KEYBOARD),
            configuration(2, 18),
            interface(0, 0, STORAGE),
            interface(1, 0, STORAGE),
        ],
    );
    assert_eq!(classes(&raw), [(0, 3)]);
    assert_eq!(routed(&raw), Route::Host);
    // Unless it is in another already, as a device from before the router
    // may be.
    let second = Descriptors::parse(&raw, Some(2)).unwrap();
    assert_eq!(second.configuration, 2);
    assert!(second.interfaces.iter().all(|i| i.class == 8));
    assert_eq!(second.interfaces.len(), 2);
}

#[test]
fn a_wrong_total_length_hides_nothing() {
    let raw = device(
        1,
        &[
            configuration(1, 18),
            interface(0, 0, KEYBOARD),
            interface(1, 0, STORAGE),
        ],
    );
    assert_eq!(routed(&raw), Route::Storage);
}

#[test]
fn a_configuration_inside_the_first_does_not_end_it() {
    for count in [1, 2] {
        let mut parts = vec![
            configuration(1, 45),
            interface(0, 0, KEYBOARD),
            configuration(2, 9),
            interface(1, 0, STORAGE),
        ];
        if count == 2 {
            parts.extend([configuration(3, 18), interface(7, 0, [1, 1, 0])]);
        }
        assert_eq!(classes(&device(count, &parts)), [(0, 3), (1, 8)]);
    }
}

#[test]
fn the_device_descriptor_is_18_bytes_whatever_it_says() {
    let mut raw = device(
        1,
        &[
            configuration(1, 27),
            interface(0, 0, STORAGE),
            configuration(1, 18),
            interface(1, 0, KEYBOARD),
        ],
    );
    raw[0] = 36;
    assert_eq!(routed(&raw), Route::Storage);
}

#[test]
fn what_is_not_a_device_is_not_parsed() {
    assert_eq!(Descriptors::parse(&[18, 1, 0], None), None);
    assert_eq!(Descriptors::parse(&[0; 18], None), None);
    assert!(classes(&device(1, &[])).is_empty());
}
