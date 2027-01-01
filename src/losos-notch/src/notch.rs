//! Whether one picture shows a notch.

use std::ops::Range;

use crate::{bezel::Bezel, picture::Picture};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// A notch, and its share of the display's width in thousandths.
    Notch(usize),
    /// The display is lit right under the middle of the frame. Also so in
    /// a picture that is too dark or too small to show the notch.
    None,
    Unsure,
}

impl Seen {
    pub fn on(picture: &Picture) -> Self {
        let Some(bezel) = Bezel::over_display(picture) else {
            return Self::Unsure;
        };
        let display = bezel.display_columns();
        let middle = display.start.midpoint(display.end);
        if (middle.saturating_sub(2)..=middle + 2).all(|column| bezel.is_deep(column)) {
            Self::deep(&bezel, &display, middle)
        } else {
            Self::lit(&bezel, &display, middle)
        }
    }

    /// The middle of the frame is deeper: a notch if that part is in the
    /// middle, flat underneath, and neither too wide nor too tall for one.
    fn deep(bezel: &Bezel, display: &Range<usize>, middle: usize) -> Self {
        let left = (0..middle)
            .rev()
            .take_while(|column| bezel.is_deep(*column));
        let right = (middle..).take_while(|column| bezel.is_deep(*column));
        let (start, end) = (middle - left.count(), middle + right.count());
        let wide = display.len();
        let share = (end - start) * 1000 / wide;
        let off = (start + end).abs_diff(display.start + display.end) * 500 / wide;

        // Its corners are round.
        let mut under: Vec<_> = (start + 3..end.saturating_sub(3))
            .map(|column| bezel.depth(column))
            .collect();
        under.sort_unstable();
        let Some(depth) = under.get(under.len() / 2).copied() else {
            return Self::Unsure;
        };
        let flat = under.iter().filter(|other| other.abs_diff(depth) <= 2);
        let is_flat = flat.count() * 10 > under.len() * 7;
        let is_low = (depth - bezel.height()) * 100 < wide * 6;
        if (41..250).contains(&share) && off < 15 && is_flat && is_low {
            Self::Notch(share)
        } else {
            Self::Unsure
        }
    }

    fn lit(bezel: &Bezel, display: &Range<usize>, middle: usize) -> Self {
        let around = display.len() * 3 / 100;
        let columns = middle.saturating_sub(around)..middle + around + 1;
        let all = columns.len();
        let lit = columns.filter(|column| bezel.depth(*column).abs_diff(bezel.height()) <= 3);
        if lit.count() * 10 > all * 8 {
            Self::None
        } else {
            Self::Unsure
        }
    }
}
