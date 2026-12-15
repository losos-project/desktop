//! Keys. GPUI says what a key press typed and which key it was in one
//! event. Text goes to the page as one key press per character, keysym
//! `0x0100_0000 + code point` as WPE expects for Unicode; a key goes only
//! when it types nothing (arrows, Enter, Backspace) or carries Ctrl or Alt,
//! so a shortcut reaches the page and a letter is never typed twice.

use std::collections::HashSet;

use gpui::Keystroke;

use super::Input;

/// The keys `WebKit` has been told are down, so that each release goes where
/// its press went whatever the modifiers are by then.
#[derive(Default)]
pub struct Keys {
    down: HashSet<u32>,
}

impl Keys {
    /// What a key going down means for the page. `held` is a repeat of a
    /// key that is still down.
    pub fn pressed(&mut self, keystroke: &Keystroke) -> Vec<Input> {
        let modifiers = &keystroke.modifiers;
        let text = keystroke.key_char.as_deref().filter(|t| !t.is_empty());
        let mut out = Vec::new();
        if let Some(text) = text.filter(|_| !modifiers.control && !modifiers.alt) {
            for c in text.chars() {
                let keyval = Self::char_keysym(c);
                out.push(Input::Key {
                    keyval,
                    pressed: true,
                });
                out.push(Input::Key {
                    keyval,
                    pressed: false,
                });
            }
            return out;
        }
        if let Some(keyval) = Self::keysym(&keystroke.key) {
            self.down.insert(keyval);
            out.push(Input::modifiers(*modifiers));
            out.push(Input::Key {
                keyval,
                pressed: true,
            });
        }
        out
    }

    /// What a key coming up means: only keys sent down are released.
    pub fn released(&mut self, keystroke: &Keystroke) -> Vec<Input> {
        let Some(keyval) = Self::keysym(&keystroke.key).filter(|k| self.down.remove(k)) else {
            return Vec::new();
        };
        vec![
            Input::Key {
                keyval,
                pressed: false,
            },
            Input::modifiers(keystroke.modifiers),
        ]
    }

    /// The keysym for a key that types nothing by itself, or for a letter
    /// or digit pressed with Ctrl or Alt, by GPUI's name for the key.
    pub fn keysym(key: &str) -> Option<u32> {
        let sym = match key {
            "enter" => 0xff0d,
            "tab" => 0xff09,
            "backspace" => 0xff08,
            "escape" => 0xff1b,
            "delete" => 0xffff,
            "insert" => 0xff63,
            "home" => 0xff50,
            "end" => 0xff57,
            "pageup" => 0xff55,
            "pagedown" => 0xff56,
            "left" => 0xff51,
            "up" => 0xff52,
            "right" => 0xff53,
            "down" => 0xff54,
            "space" => 0x20,
            _ => {
                if let Some(n) = key.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
                    return (1..=12).contains(&n).then(|| 0xffbd + n);
                }
                // Letters, digits and punctuation: their keysym is their
                // Latin-1 code, lower case for letters.
                let mut chars = key.chars();
                let c = chars.next()?;
                if chars.next().is_some() || !c.is_ascii() {
                    return None;
                }
                u32::from(c.to_ascii_lowercase())
            }
        };
        Some(sym)
    }

    /// The keysym WPE takes for a typed character.
    pub fn char_keysym(c: char) -> u32 {
        let code = c as u32;
        // Latin-1 keysyms are the code itself; everything else is
        // Unicode's plane offset by 0x0100_0000.
        if (0x20..=0x7e).contains(&code) || (0xa0..=0xff).contains(&code) {
            code
        } else {
            0x0100_0000 + code
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::Modifiers;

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
        assert!(keys
            .released(&stroke("a", Some("a"), Modifiers::default()))
            .is_empty());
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
        assert!(keys
            .released(&stroke("a", Some("a"), Modifiers::default()))
            .is_empty());
    }
}
