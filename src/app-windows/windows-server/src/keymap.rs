//! Linux key codes (linux/input-event-codes.h), which name a key's place on
//! the keyboard, as the scan codes Windows takes for the same place.
//!
//! Plain tables, so they are tested on any system.

use app_windows_protocol::modifiers;

/// A scan code and whether it is one of the extended keys, which the PC
/// keyboard sends after an `E0` byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scan {
    pub code: u16,
    pub extended: bool,
}

const fn plain(code: u16) -> Option<Scan> {
    Some(Scan {
        code,
        extended: false,
    })
}

const fn extended(code: u16) -> Option<Scan> {
    Some(Scan {
        code,
        extended: true,
    })
}

pub fn scan(code: u32) -> Option<Scan> {
    match code {
        // Escape through the keypad's dot: the codes are PC scan code set 1.
        1..=83 => plain(code as u16),
        // The key beside left shift on 102-key keyboards.
        86 => plain(0x56),
        87 => plain(0x57),
        88 => plain(0x58),
        96 => extended(0x1C),  // keypad enter
        97 => extended(0x1D),  // right control
        98 => extended(0x35),  // keypad slash
        99 => extended(0x37),  // print screen
        100 => extended(0x38), // right alt (AltGr)
        102 => extended(0x47), // home
        103 => extended(0x48), // up
        104 => extended(0x49), // page up
        105 => extended(0x4B), // left
        106 => extended(0x4D), // right
        107 => extended(0x4F), // end
        108 => extended(0x50), // down
        109 => extended(0x51), // page down
        110 => extended(0x52), // insert
        111 => extended(0x53), // delete
        125 => extended(0x5B), // left Windows key
        126 => extended(0x5C), // right Windows key
        127 => extended(0x5D), // menu
        _ => None,
    }
}

/// Whether the key is a modifier, whose own press is not typing.
pub fn is_modifier(code: u32) -> bool {
    matches!(code, 29 | 42 | 54 | 56 | 97 | 100 | 125 | 126)
}

/// Whether `held` has a modifier that makes a key a shortcut rather than
/// typing: what the host's layout printed for it does not matter then.
pub fn is_shortcut(held: u32) -> bool {
    held & (modifiers::CONTROL | modifiers::ALT | modifiers::SUPER) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_arrows() {
        // KEY_A is 30; KEY_UP is 103.
        assert_eq!(scan(30), plain(0x1E));
        assert_eq!(scan(103), extended(0x48));
        assert_eq!(scan(28), plain(0x1C));
        assert_eq!(scan(96), extended(0x1C));
        assert_eq!(scan(9999), None);
    }

    #[test]
    fn modifiers_are_known() {
        for code in [29, 42, 54, 56, 97, 100, 125, 126] {
            assert!(is_modifier(code));
            assert!(scan(code).is_some());
        }
        assert!(!is_modifier(30));
        assert!(is_shortcut(modifiers::CONTROL));
        assert!(!is_shortcut(modifiers::SHIFT | modifiers::CAPS_LOCK));
    }
}
