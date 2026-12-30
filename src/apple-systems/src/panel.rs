//! What `ikernel` and a window say to each other: the system's pictures one
//! way, fingers and keys the other (iDroid's kernel/hostlink.h).

use std::io::{self, Read};

/// A picture of the system's screen, as Wayland wants its pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// Something the system says.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Shows(Picture),
    /// Whether the screen is on.
    Power(bool),
}

/// What a finger does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Touch {
    Down,
    Moves,
    Up,
}

/// Something the person does, with places from 0 to 1 across the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Touch(Touch, f32, f32),
    /// The button that turns the screen on and off.
    Side(bool),
    /// There is a keyboard from now on.
    Keyboard,
    /// A key of it, by its number on USB keyboards.
    Key(u32, bool),
    /// A wheel: a watch's crown, or the mouse's.
    Wheel(f32),
}

impl Said {
    /// The largest picture taken: one of 4096 by 4096.
    const LARGEST: usize = 64 << 20;

    /// The next thing said that a window has use for.
    pub fn read(from: &mut impl Read) -> io::Result<Self> {
        loop {
            let mut record = [0; 16];
            from.read_exact(&mut record)?;
            let number = |at: usize| {
                let bytes = [record[at], record[at + 1], record[at + 2], record[at + 3]];
                u32::from_le_bytes(bytes)
            };
            match &record[..4] {
                b"IDFB" => return Self::picture(from, number(4), number(8)),
                b"IDPW" => return Ok(Self::Power(number(4) != 0)),
                // Everything else is as short, and says nothing to a window.
                [b'I', ..] => {}
                _ => return Err(io::Error::other("not a system's screen")),
            }
        }
    }

    fn picture(from: &mut impl Read, width: u32, height: u32) -> io::Result<Self> {
        let sides = (usize::try_from(width), usize::try_from(height));
        let (Ok(width), Ok(height)) = sides else {
            return Err(io::Error::other("a picture without a size"));
        };
        let size = width
            .checked_mul(height)
            .and_then(|size| size.checked_mul(4))
            .filter(|size| (1..=Self::LARGEST).contains(size))
            .ok_or_else(|| io::Error::other("a picture without a usable size"))?;
        let mut pixels = vec![0; size];
        from.read_exact(&mut pixels)?;
        // Red first there, blue first here.
        pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|pixel| pixel.swap(0, 2));
        Ok(Self::Shows(Picture {
            width,
            height,
            pixels,
        }))
    }
}

impl Input {
    /// The keyboard's place among eight.
    const SLOT: u32 = 0;
    /// It is there, with every modifier and Caps Lock.
    const EVERY_KEY: u32 = 1 | 0xFF << 8 | 1 << 16;
    const CONSUMER: u32 = 0x0C;
    const KEYBOARD: u32 = 0x07;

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
            Self::Side(down) => Self::record(*b"IDKY", [Self::CONSUMER, 0x30, down.into(), 0]),
            Self::Key(key, down) => {
                let key = [Self::SLOT, Self::KEYBOARD, key, down.into()];
                Self::record(*b"IDKK", key)
            }
            Self::Wheel(turn) => Self::record(*b"IDCR", [turn.to_bits(), 0, 0, 0]),
            Self::Keyboard => Self::keyboard(),
        }
    }

    fn record(kind: [u8; 4], numbers: [u32; 4]) -> Vec<u8> {
        let numbers = numbers.into_iter().flat_map(u32::to_le_bytes);
        kind.into_iter().chain(numbers).collect()
    }

    /// The keyboard's maker, model and keys, its own number and its name.
    fn keyboard() -> Vec<u8> {
        let mut bytes = b"IDKB".to_vec();
        for number in [Self::SLOT, 1, 1, Self::EVERY_KEY] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_pictures_between_other_records() {
        let mut said = Vec::new();
        said.extend(Input::record(*b"IDSR", [1, 2, 3, 0])[..16].iter());
        for number in [2_u32, 1, 9] {
            if number == 2 {
                said.extend(b"IDFB");
            }
            said.extend(number.to_le_bytes());
        }
        said.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        let picture = Said::read(&mut said.as_slice()).unwrap();
        let expected = Picture {
            width: 2,
            height: 1,
            pixels: vec![3, 2, 1, 4, 7, 6, 5, 8],
        };
        assert_eq!(picture, Said::Shows(expected));
        let huge = [b"IDFB".as_slice(), &[255; 12]].concat();
        assert!(Said::read(&mut huge.as_slice()).is_err());
    }

    #[test]
    fn writes_records_of_the_length_ikernel_reads() {
        let touch = Input::Touch(Touch::Up, 0.5, 1.0).bytes();
        assert_eq!((&touch[..4], touch[8], touch.len()), (&b"IDTC"[..], 2, 20));
        assert_eq!(Input::Side(true).bytes().len(), 20);
        assert_eq!(Input::Keyboard.bytes().len(), 8 + 180);
    }
}
