//! A picture of a guest's screen, and the one thing looked for in it.

/// A screen as QEMU's `screendump` writes it: a PPM file.
pub struct Picture<'a> {
    width: usize,
    height: usize,
    /// Red, green and blue of each pixel, row by row.
    pixels: &'a [u8],
}

impl<'a> Picture<'a> {
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        let mut parts = file.splitn(4, |&byte| byte == b'\n');
        let kind = parts.next()?;
        let size = std::str::from_utf8(parts.next()?).ok()?;
        let depth = parts.next()?;
        let pixels = parts.next()?;
        let (width, height) = size.split_once(' ')?;
        let picture = Self {
            width: width.parse().ok()?,
            height: height.parse().ok()?,
            pixels,
        };
        let bytes = picture.width.checked_mul(picture.height)?.checked_mul(3)?;
        (kind == b"P6" && depth == b"255" && bytes == pixels.len()).then_some(picture)
    }

    /// Whether this is what macOS' kernel shows when it finds no disk to
    /// start from: a grey ring in the middle of a black screen, with a bar
    /// through it from the upper left to the lower right.
    pub fn is_stop_sign(&self) -> bool {
        // The ring is a twenty-seventh of the screen high, or twice that.
        (self.height / 80..self.height / 16).any(|radius| self.has_sign(radius))
    }

    /// Whether that sign is there with a ring of `radius`, to the middle of
    /// its line.
    fn has_sign(&self, radius: usize) -> bool {
        let Ok(radius) = i32::try_from(radius) else {
            return false;
        };
        let straight = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let bar = [(1, 1), (-1, -1)];
        let across = [(1, -1), (-1, 1)];
        // Per mille of the radius; 707 of both ways is the ring's corner.
        let lit = |ways: &[(i32, i32)], mille: i32| {
            ways.iter()
                .filter(|(x, y)| self.is_lit(x * mille * radius / 1000, y * mille * radius / 1000))
                .count()
        };
        let ring = lit(&straight, 1000) == 4 && lit(&bar, 707) == 2 && lit(&across, 707) == 2;
        let through = self.is_lit(0, 0) && lit(&bar, 350) == 2;
        let empty = lit(&straight, 600) == 0 && lit(&across, 350) == 0;
        let outside = lit(&straight, 1300) == 0 && lit(&bar, 1000) == 0 && lit(&across, 1000) == 0;
        ring && through && empty && outside
    }

    /// Whether the pixel that far from the middle is not black.
    fn is_lit(&self, right: i32, down: i32) -> bool {
        let at = |size: usize, by: i32| {
            let place = i32::try_from(size / 2).ok()?.checked_add(by)?;
            usize::try_from(place).ok().filter(|&place| place < size)
        };
        let pixel = at(self.width, right)
            .zip(at(self.height, down))
            .and_then(|(x, y)| self.pixels.get((y * self.width + x) * 3..)?.get(..3));
        // The sign is grey, about 120 of 255.
        pixel.is_some_and(|pixel| pixel.iter().any(|&part| part > 48))
    }
}

#[cfg(test)]
mod tests;
