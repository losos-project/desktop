use super::Key;

#[test]
fn numbers_keys_as_usb_does() {
    // A, 1, Enter, F12, up and the right Super.
    let keys = [
        (30, 4),
        (2, 0x1E),
        (28, 0x28),
        (88, 0x45),
        (103, 0x52),
        (126, 0xE7),
    ];
    for (code, number) in keys {
        assert_eq!(Key::number(code), Some(number));
    }
    assert_eq!(Key::number(300), None);
}
