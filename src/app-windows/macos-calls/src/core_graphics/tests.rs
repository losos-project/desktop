use super::*;

#[test]
fn a_key_types_the_characters_it_is_given() {
    let event = CGEvent::new_keyboard_event(None, 0, true).unwrap();
    let typed: Vec<u16> = "ľ€🙂".encode_utf16().collect();
    Characters::set(&event, &typed);
    let (mut read, mut length) = ([0u16; 20], 0);
    // SAFETY: the buffer has the length it is said to.
    unsafe {
        CGEvent::keyboard_get_unicode_string(
            Some(&event),
            read.len() as _,
            &raw mut length,
            read.as_mut_ptr(),
        );
    }
    assert_eq!(usize::try_from(length), Ok(typed.len()));
    assert_eq!(read[..typed.len()], typed);
}

#[test]
fn every_listed_window_has_a_number_and_a_process() {
    for window in ListedWindow::on_screen() {
        assert!(window.id() > 0 && window.pid() > 0, "{window:?}");
    }
}
