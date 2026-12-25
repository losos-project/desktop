use super::*;

fn stroke(key: &str, typed: Option<&str>, modifiers: Modifiers) -> Keystroke {
    Keystroke {
        modifiers,
        key: key.into(),
        key_char: typed.map(Into::into),
    }
}

fn ctrl() -> Modifiers {
    Modifiers {
        control: true,
        ..Modifiers::default()
    }
}

#[test]
fn keysyms() {
    assert_eq!(Keys::keysym("enter"), Some(0xff0d));
    assert_eq!(Keys::keysym("a"), Some('a' as u32));
    assert_eq!(Keys::keysym("5"), Some('5' as u32));
    assert_eq!(Keys::keysym("f1"), Some(0xffbe));
    assert_eq!(Keys::keysym("f12"), Some(0xffc9));
    assert_eq!(Keys::keysym("f13"), None);
    assert_eq!(Keys::char_keysym('a'), 0x61);
    assert_eq!(Keys::char_keysym('é'), 0xe9);
    assert_eq!(Keys::char_keysym('€'), 0x0100_20ac);
}

#[test]
fn letters_go_as_text_and_shortcuts_as_keys() {
    let mut keys = Keys::default();
    let typed = keys.pressed(&stroke("a", Some("a"), Modifiers::default()));
    assert_eq!(
        typed,
        vec![
            Input::Key {
                keyval: 0x61,
                pressed: true
            },
            Input::Key {
                keyval: 0x61,
                pressed: false
            }
        ]
    );
    assert_eq!(
        keys.released(&stroke("a", Some("a"), Modifiers::default())),
        []
    );
    let shortcut = keys.pressed(&stroke("a", None, ctrl()));
    assert_eq!(
        shortcut.last(),
        Some(&Input::Key {
            keyval: 0x61,
            pressed: true
        })
    );
}

#[test]
fn a_release_goes_to_the_key_that_was_sent_down() {
    let mut keys = Keys::default();
    keys.pressed(&stroke("a", None, ctrl()));
    // Ctrl came up first: the letter's release is still sent.
    let up = keys.released(&stroke("a", Some("a"), Modifiers::default()));
    assert_eq!(
        up.first(),
        Some(&Input::Key {
            keyval: 0x61,
            pressed: false
        })
    );
    assert_eq!(
        keys.released(&stroke("a", Some("a"), Modifiers::default())),
        []
    );
}
