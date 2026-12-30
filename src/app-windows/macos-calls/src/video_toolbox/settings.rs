//! What an encoder is asked for.

/// How an encoder is set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    width: usize,
    height: usize,
    pictures_per_second: i32,
    bit_rate: i32,
}

impl Settings {
    /// For pictures of `width` times `height` pixels, of which to expect
    /// `pictures_per_second`, in `bit_rate` bits a second on average.
    #[must_use]
    pub fn new(width: usize, height: usize, pictures_per_second: i32, bit_rate: i32) -> Self {
        Self {
            width,
            height,
            pictures_per_second,
            bit_rate,
        }
    }

    pub(super) fn width(&self) -> usize {
        self.width
    }

    pub(super) fn height(&self) -> usize {
        self.height
    }

    pub(super) fn pictures_per_second(&self) -> i32 {
        self.pictures_per_second
    }

    pub(super) fn bit_rate(&self) -> i32 {
        self.bit_rate
    }
}
