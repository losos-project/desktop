//! What a window's video shows.

use std::{fs, path::Path};

use app_trial::Failure;
use openh264::{
    decoder::{DecodedYUV, Decoder},
    formats::YUVSource,
};

/// The last picture of a window, as it comes in.
pub struct Picture {
    decoder: Decoder,
    size: (usize, usize),
    pixels: Vec<u8>,
    drawn: bool,
}

impl Picture {
    pub fn new() -> Result<Self, Failure> {
        Ok(Self {
            decoder: Decoder::new()?,
            size: (0, 0),
            pixels: Vec::new(),
            drawn: false,
        })
    }

    /// Takes the next piece of the video.
    pub fn take(&mut self, video: &[u8]) -> Result<(), Failure> {
        let Some(picture) = self.decoder.decode(video)? else {
            return Ok(());
        };
        self.size = picture.dimensions();
        self.drawn = Self::shows_something(&picture);
        self.pixels.resize(picture.rgb8_len(), 0);
        picture.write_rgb8(&mut self.pixels);
        Ok(())
    }

    /// Whether anything is drawn in it: at least one pixel in a thousand is
    /// clearly brighter or darker than what most of it is.
    pub fn is_drawn(&self) -> bool {
        self.drawn
    }

    fn shows_something(picture: &DecodedYUV) -> bool {
        let (width, _) = picture.dimensions();
        let (stride, _, _) = picture.strides();
        let mut count = [0_usize; 256];
        for row in picture.y().chunks(stride) {
            for pixel in row.iter().take(width) {
                count[usize::from(*pixel)] += 1;
            }
        }
        let all: usize = count.iter().sum();
        let most = (0..count.len()).max_by_key(|level| count[*level]);
        let most = most.unwrap_or(0);
        let near = most.saturating_sub(12)..=(most + 12).min(255);
        let same: usize = count[near].iter().sum();
        all > 0 && (all - same) * 1000 >= all
    }

    /// Saves it for a person to look at.
    pub fn save(&self, file: &Path) -> Result<(), Failure> {
        let (width, height) = self.size;
        let mut image = format!("P6\n{width} {height}\n255\n").into_bytes();
        image.extend(&self.pixels);
        Ok(fs::write(file, image)?)
    }
}

#[cfg(test)]
pub mod tests;
