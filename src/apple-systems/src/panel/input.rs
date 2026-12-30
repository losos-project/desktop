//! What the person does at the window, as `ikernel` reads it.

/// What a finger does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Touch {
    Down,
    Moves,
    Up,
}

/// The Apple TV's remote, whose touch surface is the window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Remote {
    Select,
    Back,
    Home,
    Play,
    Right,
    Left,
    Down,
    Up,
}

impl Remote {
    /// The button's set and number on USB devices.
    const fn usage(self) -> [u32; 2] {
        match self {
            Self::Select => [Usage::Keyboard as u32, 0x28],
            Self::Back => [Usage::Keyboard as u32, 0x29],
            Self::Right => [Usage::Keyboard as u32, 0x4F],
            Self::Left => [Usage::Keyboard as u32, 0x50],
            Self::Down => [Usage::Keyboard as u32, 0x51],
            Self::Up => [Usage::Keyboard as u32, 0x52],
            Self::Home => [Usage::Consumer as u32, 0x60],
            Self::Play => [Usage::Consumer as u32, 0xCD],
        }
    }
}

/// Something the person does, with places from 0 to 1 across the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Touch(Touch, f32, f32),
    /// A mouse, with a bit for each button that is down.
    Mouse(u32, f32, f32),
    /// The button that turns the screen on and off.
    Side(bool),
    /// A button of the Apple TV's remote.
    Remote(Remote, bool),
    /// There is a keyboard from now on.
    Keyboard,
    /// A key of it, by its number on USB keyboards.
    Key(u32, bool),
    /// A wheel: a watch's crown, or the mouse's, up and down and sideways.
    Wheel(f32, f32),
}

/// Which of a USB device's sets of keys a key is of.
#[derive(Clone, Copy)]
enum Usage {
    Keyboard = 0x07,
    Consumer = 0x0C,
}

impl Input {
    /// The keyboard's place among eight.
    const fn slot() -> u32 {
        0
    }

    /// The keyboard is there, with every modifier and Caps Lock.
    const fn every_key() -> u32 {
        1 | 0xFF << 8 | 1 << 16
    }

    pub fn bytes(self) -> Vec<u8> {
        match self {
            Self::Touch(touch, x, y) => {
                let phase = match touch {
                    Touch::Down => 0,
                    Touch::Moves => 1,
                    Touch::Up => 2,
                };
                Self::record(*b"IDTC", [0, phase, x.to_bits(), y.to_bits()])
            }
            // The place is the pointer's on the screen, not how far it went.
            Self::Mouse(buttons, x, y) => {
                Self::record(*b"IDPT", [buttons, 1, x.to_bits(), y.to_bits()])
            }
            Self::Side(down) => {
                Self::record(*b"IDKY", [Usage::Consumer as u32, 0x30, down.into(), 0])
            }
            Self::Remote(button, down) => {
                let [page, number] = button.usage();
                Self::record(*b"IDKY", [page, number, down.into(), 0])
            }
            Self::Key(key, down) => {
                let key = [Self::slot(), Usage::Keyboard as u32, key, down.into()];
                Self::record(*b"IDKK", key)
            }
            Self::Wheel(down, right) => {
                Self::record(*b"IDCR", [down.to_bits(), right.to_bits(), 0, 0])
            }
            Self::Keyboard => Self::keyboard(),
        }
    }

    pub(super) fn record(kind: [u8; 4], numbers: [u32; 4]) -> Vec<u8> {
        let numbers = numbers.into_iter().flat_map(u32::to_le_bytes);
        kind.into_iter().chain(numbers).collect()
    }

    /// The keyboard's maker, model and keys, its own number and its name.
    fn keyboard() -> Vec<u8> {
        let mut bytes = b"IDKB".to_vec();
        for number in [Self::slot(), 1, 1, Self::every_key()] {
            bytes.extend(number.to_le_bytes());
        }
        let mut text = |text: &str, length: usize| {
            let end = bytes.len() + length;
            bytes.extend(text.as_bytes());
            bytes.resize(end, 0);
        };
        text("6c6f736f-7300-4000-8000-000000000001", 40);
        text("Keyboard", 128);
        bytes
    }
}
