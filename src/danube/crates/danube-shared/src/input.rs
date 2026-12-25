//! What WPE's view takes as input: positions relative to the page, buttons
//! by number, and keys as X keysyms, which is how WPE names a key whatever
//! platform it runs on.

/// One input event for the page, in logical pixels from its top left.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Move {
        x: f64,
        y: f64,
    },
    Button {
        x: f64,
        y: f64,
        button: u32,
        pressed: bool,
    },
    /// At the pointer's last position: a wheel event carries none of
    /// `WebKit`'s.
    Scroll {
        dx: f64,
        dy: f64,
        precise: bool,
    },
    Key {
        keyval: u32,
        pressed: bool,
    },
    Leave,
    /// The keyboard modifiers now held, in WPE's bits; carried by every
    /// event after it.
    Modifiers(u32),
}

impl Input {
    /// Ctrl and the letter `c`, pressed and released: what Copy, Cut and
    /// Paste are to a page that has no clipboard command.
    #[must_use]
    pub fn ctrl_key(c: char) -> Vec<Self> {
        let keyval = c as u32;
        vec![
            Self::Modifiers(danube_webkit::ffi::WPE_MODIFIER_KEYBOARD_CONTROL),
            Self::Key {
                keyval,
                pressed: true,
            },
            Self::Key {
                keyval,
                pressed: false,
            },
            Self::Modifiers(0),
        ]
    }
}
