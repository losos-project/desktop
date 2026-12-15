//! Linux key codes (linux/input-event-codes.h), which name a key's place on
//! the keyboard, as what Windows takes for the same place: a scan code for
//! most keys, a virtual key for the extended ones.

use app_windows_protocol::modifiers;

/// How to press a key on Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// By its place on the keyboard (PC scan code set 1).
    Scan(u16),
    /// By its virtual key, for the keys that follow an `E0` byte.
    Virtual(u32),
}

/// Keys are looked up and classified here.
pub struct Keys;

impl Keys {
    /// How to press the key a Linux code names, if Windows has one.
    pub fn press(code: u32) -> Option<Press> {
        let scan = |code: u32| u16::try_from(code).ok().map(Press::Scan);
        match code {
            // Escape through the keypad's dot: the codes are scan code set 1.
            1..=83 => scan(code),
            // The key beside left shift on 102-key keyboards.
            86..=88 => scan(code - 86 + 0x56),
            _ => Self::extended(code).map(Press::Virtual),
        }
    }

    fn extended(code: u32) -> Option<u32> {
        Some(match code {
            96 => 0x0D,  // keypad enter, as the main one
            97 => 0xA3,  // right control
            98 => 0x6F,  // keypad slash
            99 => 0x2C,  // print screen
            100 => 0xA5, // right alt (AltGr)
            102 => 0x24, // home
            103 => 0x26, // up
            104 => 0x21, // page up
            105 => 0x25, // left
            106 => 0x27, // right
            107 => 0x23, // end
            108 => 0x28, // down
            109 => 0x22, // page down
            110 => 0x2D, // insert
            111 => 0x2E, // delete
            125 => 0x5B, // left Windows key
            126 => 0x5C, // right Windows key
            127 => 0x5D, // menu
            _ => return None,
        })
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_arrows() {
        // KEY_A is 30; KEY_UP is 103.
        assert_eq!(Keys::press(30), Some(Press::Scan(0x1E)));
        assert_eq!(Keys::press(103), Some(Press::Virtual(0x26)));
        assert_eq!(Keys::press(28), Some(Press::Scan(0x1C)));
        assert_eq!(Keys::press(9999), None);
    }

    #[test]
    fn modifiers_are_known() {
        for code in [29, 42, 54, 56, 97, 100, 125, 126] {
            assert!(Keys::is_modifier(code));
            assert!(Keys::press(code).is_some());
        }
        assert!(!Keys::is_modifier(30));
        assert!(Keys::is_shortcut(modifiers::CONTROL));
        assert!(!Keys::is_shortcut(modifiers::SHIFT | modifiers::CAPS_LOCK));
    }
}
