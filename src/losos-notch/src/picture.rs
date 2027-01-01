//! A picture, as what is black in it and what is not.

use std::io::Cursor;

use image::{ImageReader, Limits, RgbImage};

/// Which pixels are as black as the frame around a display.
pub struct Picture {
    wide: usize,
    dark: Vec<bool>,
}

impl Picture {
    /// Decodes a file, unless it is larger than a preview can be.
    pub fn read(file: &[u8]) -> Option<Self> {
        let mut reader = ImageReader::new(Cursor::new(file))
            .with_guessed_format()
            .ok()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(2000);
        limits.max_image_height = Some(2000);
        reader.limits(limits);
        Self::of(&reader.decode().ok()?.into_rgb8())
    }

    /// Black is the commonest of the dark shades, and what is close to it.
    pub fn of(image: &RgbImage) -> Option<Self> {
        let wide = usize::try_from(image.width()).ok()?;
        let shade = |[red, green, blue]: [u8; 3]| red.max(green).max(blue);
        let shades: Vec<u8> = image.pixels().map(|pixel| shade(pixel.0)).collect();
        let mut counts = [0_usize; 40];
        for shade in &shades {
            if let Some(count) = counts.get_mut(usize::from(*shade)) {
                *count += 1;
            }
        }
        if counts.iter().sum::<usize>() < 50 {
            return None;
        }
        // The darker one of two that are as common.
        let counts = (0..40_u8).zip(counts).rev();
        let (black, _) = counts.max_by_key(|(_, count)| *count)?;
        let limit = (black + 7).max(10);
        let dark = shades.iter().map(|shade| *shade <= limit).collect();
        Some(Self { wide, dark }.without_specks())
    }

    /// Fills small bright spots in the black, such as the camera's, by
    /// growing the black and shrinking it again. The top rows stay as they
    /// are: there is nothing above them to shrink back from.
    fn without_specks(self) -> Self {
        let size = ((self.wide * 12 / 1000) | 1).max(3);
        let reach = size / 2;
        let grown = self.spread(reach, true);
        let mut filled = grown.spread(reach, false);
        let top = (size * self.wide).min(self.dark.len());
        filled.dark[..top].copy_from_slice(&self.dark[..top]);
        filled
    }

    /// Every pixel takes `value` if one up to `reach` away, across or up
    /// and down, has it.
    fn spread(&self, reach: usize, value: bool) -> Self {
        let (wide, tall) = (self.wide, self.tall());
        let near = |from: &[bool], pixel: usize, place: usize, end: usize, step: usize| {
            let start = pixel - place * step;
            let range = place.saturating_sub(reach)..(place + reach + 1).min(end);
            range
                .into_iter()
                .any(|other| from[start + other * step] == value)
                == value
        };
        let pixels = 0..self.dark.len();
        let across: Vec<bool> = pixels
            .clone()
            .map(|pixel| near(&self.dark, pixel, pixel % wide, wide, 1))
            .collect();
        let dark = pixels
            .map(|pixel| near(&across, pixel, pixel / wide, tall, wide))
            .collect();
        Self { wide, dark }
    }

    pub fn wide(&self) -> usize {
        self.wide
    }

    pub fn tall(&self) -> usize {
        self.dark.len() / self.wide.max(1)
    }

    /// One row, from left to right.
    pub fn row(&self, row: usize) -> &[bool] {
        &self.dark[row * self.wide..][..self.wide]
    }

    /// How many pixels below `row` the black goes on in this column, or the
    /// whole height if it never ends.
    pub fn depth(&self, row: usize, column: usize) -> usize {
        let down = self.dark[row * self.wide + column..].iter();
        let end = down.step_by(self.wide).position(|dark| !dark);
        end.unwrap_or(self.tall())
    }
}
