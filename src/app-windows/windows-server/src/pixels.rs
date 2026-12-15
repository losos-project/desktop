//! Whole pixels from fractions of them.

/// A number of pixels in a fraction, rounded to a whole number.
pub trait Pixels {
    /// The nearest whole number, or 0 where there is none (not a number,
    /// or beyond what a pixel count holds).
    fn pixels(self) -> i32;
}

impl Pixels for f64 {
    fn pixels(self) -> i32 {
        // Parsing is the one conversion Rust checks; `as` would clip.
        format!("{:.0}", self.round()).parse().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::Pixels;

    #[test]
    fn rounds_and_never_wraps() {
        assert_eq!(2.5_f64.pixels(), 3);
        assert_eq!((-1.4_f64).pixels(), -1);
        assert_eq!(f64::NAN.pixels(), 0);
        assert_eq!(1e30_f64.pixels(), 0);
    }
}
