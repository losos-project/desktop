//! A key chord, as a shortcut names it.

use gpui::Keystroke;

/// A key chord: modifiers held exactly as written, and the key by GPUI's
/// name for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    control: bool,
    shift: bool,
    alt: bool,
    key: String,
}

impl Chord {
    pub fn new(control: bool, shift: bool, alt: bool, key: &str) -> Self {
        Self {
            control,
            shift,
            alt,
            key: key.to_owned(),
        }
    }

    /// An extension manifest's shortcut (`Ctrl+Shift+L`, `Alt+Comma`),
    /// whose key has a name of its own; `None` for one that cannot be
    /// pressed.
    pub fn parse(text: &str) -> Option<Self> {
        let mut chord = Self::new(false, false, false, "");
        let mut last = None;
        for part in text.split('+') {
            match part {
                "Ctrl" | "Command" | "MacCtrl" => chord.control = true,
                "Shift" => chord.shift = true,
                "Alt" => chord.alt = true,
                other => last = Some(other),
            }
        }
        chord.key = match last? {
            "Period" => ".".to_owned(),
            "Comma" => ",".to_owned(),
            name @ ("Up" | "Down" | "Left" | "Right" | "Space" | "Tab" | "Home" | "End"
            | "Insert" | "Delete" | "PageUp" | "PageDown") => name.to_ascii_lowercase(),
            other if other.chars().count() == 1 => other.to_ascii_lowercase(),
            other if other.starts_with('F') && other[1..].parse::<u8>().is_ok() => {
                other.to_ascii_lowercase()
            }
            _ => return None,
        };
        // As in Chrome, a shortcut holds Ctrl or Alt (or is a function key):
        // a bare letter or digit is typing, and no extension may take it.
        let function_key = chord.key.len() > 1
            && chord.key.starts_with('f')
            && chord.key[1..].parse::<u8>().is_ok();
        if !(chord.control || chord.alt || function_key) {
            return None;
        }
        Some(chord)
    }

    /// Whether `keystroke` is this chord, with no other modifier held.
    pub fn is(&self, keystroke: &Keystroke) -> bool {
        let m = &keystroke.modifiers;
        m.control == self.control
            && m.shift == self.shift
            && m.alt == self.alt
            && !m.platform
            && keystroke.key == self.key
    }
}

#[cfg(test)]
mod tests {
    use gpui::Modifiers;

    use super::*;

    fn stroke(key: &str, modifiers: Modifiers) -> Keystroke {
        Keystroke {
            modifiers,
            key: key.into(),
            key_char: None,
        }
    }

    #[test]
    fn manifest_shortcuts_are_exact() {
        let shortcut = Chord::parse("Ctrl+Shift+L").unwrap();
        let both = Modifiers {
            control: true,
            shift: true,
            ..Modifiers::default()
        };
        assert!(shortcut.is(&stroke("l", both)));
        // Ctrl+L alone is the palette's, not this one.
        assert!(!shortcut.is(&stroke("l", Modifiers::control())));
        let comma = Chord::parse("Alt+Comma").unwrap();
        assert!(comma.is(&stroke(",", Modifiers::alt())));
        assert!(Chord::parse("Ctrl+MediaPlayPause").is_none());
        assert!(Chord::parse("Ctrl").is_none());
        assert!(Chord::parse("A").is_none());
        assert!(Chord::parse("Shift+7").is_none());
        assert!(Chord::parse("F5")
            .unwrap()
            .is(&stroke("f5", Modifiers::default())));
    }
}
