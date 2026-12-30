//! What `ikernel` and a window say to each other: the system's pictures one
//! way, fingers and keys the other (iDroid's kernel/hostlink.h).

use std::io::{self, Read};

mod input;

pub use input::{Input, Remote, Touch};

/// A picture of the system's screen, as Wayland wants its pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Picture {
    /// What a screen that is off shows.
    pub fn black() -> Self {
        Self {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        }
    }

    /// Its width and height.
    pub const fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Its rows, from the top.
    pub fn rows(&self) -> impl Iterator<Item = &[u8]> {
        self.pixels.chunks_exact((self.width * 4).max(1))
    }

    pub const fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }
}

/// Something the system says.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Shows(Picture),
    /// Whether the screen is on.
    Power(bool),
}

impl Said {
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
        // One of 4096 by 4096.
        let largest = 64 << 20;
        let size = width
            .checked_mul(height)
            .and_then(|size| size.checked_mul(4))
            .filter(|size| (1..=largest).contains(size))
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

#[cfg(test)]
mod tests;
