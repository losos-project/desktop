//! Linux key codes, which say where a key is on the keyboard, to macOS's
//! virtual key codes (Carbon's kVK_*), which say the same thing.
//!
//! Both name positions, not characters, so a key lands where it is on the
//! layout macOS has selected. The host's Alt is the Mac's Option and its
//! logo key the Mac's Command, where they sit on a Mac's keyboard; Insert,
//! which a Mac lacks, is Help, as in the place Apple's extended keyboards
//! put it.

mod keys;

use app_windows_protocol::modifiers;

/// The virtual key code for a Linux key code, or `None` for keys macOS has
/// no code for.
pub fn mac_key(code: u32) -> Option<u16> {
    keys::main_block(code)
        .or_else(|| keys::function_row(code))
        .or_else(|| keys::keypad(code))
        .or_else(|| keys::others(code))
}

/// Whether a Linux key code is a modifier, which macOS takes as a change
/// of flags rather than as a key going down.
pub fn is_modifier(code: u32) -> bool {
    matches!(code, 29 | 42 | 54 | 56 | 58 | 97 | 100 | 125 | 126)
}

/// `CGEventFlags`' bits for the protocol's modifier bits.
pub fn mac_flags(held: u32) -> u64 {
    let mut flags = 0;
    if held & modifiers::SHIFT != 0 {
        flags |= 0x0002_0000; // kCGEventFlagMaskShift
    }
    if held & modifiers::CONTROL != 0 {
        flags |= 0x0004_0000; // kCGEventFlagMaskControl
    }
    if held & modifiers::ALT != 0 {
        flags |= 0x0008_0000; // kCGEventFlagMaskAlternate
    }
    if held & modifiers::SUPER != 0 {
        flags |= 0x0010_0000; // kCGEventFlagMaskCommand
    }
    if held & modifiers::CAPS_LOCK != 0 {
        flags |= 0x0001_0000; // kCGEventFlagMaskAlphaShift
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_land_where_they_are() {
        // Q W E R T Y along the top row, A S D F along the middle.
        let row: Vec<_> = (16..=21).map(|c| mac_key(c).unwrap()).collect();
        assert_eq!(row, [0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x10]);
        assert_eq!(mac_key(30), Some(0x00));
        assert_eq!(mac_key(125), Some(0x37));
        assert_eq!(mac_key(999), None);
    }

    #[test]
    fn no_two_keys_share_a_code() {
        let mut seen = std::collections::HashMap::new();
        for code in 0..256 {
            if let Some(mac) = mac_key(code) {
                assert_eq!(seen.insert(mac, code), None, "kVK {mac:#x} twice");
            }
        }
    }

    #[test]
    fn flags() {
        assert_eq!(mac_flags(modifiers::SUPER | modifiers::SHIFT), 0x0012_0000);
    }
}
