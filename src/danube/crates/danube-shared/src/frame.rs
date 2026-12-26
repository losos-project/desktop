//! A picture of a page, as `WebKit` drew it.

/// `WebKit`'s frame for a tab: `width` by `height` device pixels of B, G, R,
/// A bytes with the colour already multiplied by the alpha, which is how
/// GPUI takes an image and how WPE hands one over.
#[derive(Debug)]
pub struct Frame {
    width: u32,
    height: u32,
    bgra: Vec<u8>,
}

impl Frame {
    /// WPE's buffer of `width` by `height` pixels, copied without the
    /// padding at the end of each row; `None` when the buffer is too short
    /// for its size.
    #[must_use]
    pub fn from_buffer(pixels: &[u8], width: usize, height: usize) -> Option<Self> {
        let stride = pixels.len().checked_div(height)?;
        if stride < width * 4 {
            return None;
        }
        let mut bgra = Vec::with_capacity(width * height * 4);
        for row in pixels.chunks_exact(stride).take(height) {
            bgra.extend_from_slice(&row[..width * 4]);
        }
        Some(Self {
            width: u32::try_from(width).ok()?,
            height: u32::try_from(height).ok()?,
            bgra,
        })
    }

    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The bytes as they came, B, G, R, A.
    #[must_use]
    pub fn into_bgra(self) -> Vec<u8> {
        self.bgra
    }

    /// The pixels as R, G, B, A with the colour still multiplied by the
    /// alpha, which is what derisk reads from a page shown as the
    /// background.
    #[must_use]
    pub fn rgba(&self) -> Vec<u8> {
        let mut out = self.bgra.clone();
        for pixel in out.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_drop_their_row_padding() {
        // 2x2 pixels, rows padded to 12 bytes: BGRA blue, then red.
        let row = [255, 0, 0, 255, 0, 0, 255, 255, 9, 9, 9, 9];
        let pixels: Vec<u8> = row.iter().chain(row.iter()).copied().collect();
        let frame = Frame::from_buffer(&pixels, 2, 2).unwrap();
        assert_eq!((frame.width(), frame.height()), (2, 2));
        assert_eq!(
            frame.rgba()[..8],
            [0, 0, 255, 255, 255, 0, 0, 255],
            "blue then red as RGBA"
        );
        assert_eq!(frame.into_bgra().len(), 16);
    }

    #[test]
    fn a_short_buffer_is_no_frame() {
        assert!(Frame::from_buffer(&[0; 7], 2, 1).is_none());
        assert!(Frame::from_buffer(&[], 2, 0).is_none());
    }
}
