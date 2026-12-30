use super::*;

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

#[test]
fn the_apple_tvs_remote_is_on_the_keyboard() {
    assert_eq!(Key::button(28), Some(Remote::Select));
    assert_eq!(Key::button(1), Some(Remote::Back));
    assert_eq!(Key::button(30), None);
}
