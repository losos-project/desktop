//! What all the pictures say together.

use std::fmt;

use crate::notch::Seen;

pub struct Votes {
    /// The widths of the notches seen, the narrowest first.
    widths: Vec<usize>,
    pictures: usize,
}

impl From<Vec<Seen>> for Votes {
    fn from(seen: Vec<Seen>) -> Self {
        let pictures = seen.len();
        let widths = seen.into_iter().filter_map(|one| match one {
            Seen::Notch(width) => Some(width),
            Seen::None | Seen::Unsure => None,
        });
        let mut widths: Vec<_> = widths.collect();
        widths.sort_unstable();
        Self { widths, pictures }
    }
}

impl Votes {
    /// The notch's width, 0 without one. Four pictures have to agree on it:
    /// among those of a laptop without a notch, one or two can be of another
    /// laptop or look like it. Pictures without one say little, since a dark
    /// wallpaper hides it.
    pub fn width(&self) -> usize {
        let middle = self.widths.get(self.widths.len() / 2).copied();
        let width = middle.unwrap_or_default();
        let agree = self
            .widths
            .iter()
            .filter(|other| other.abs_diff(width) <= 20);
        if agree.count() >= 4 { width } else { 0 }
    }
}

impl fmt::Display for Votes {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let (shown, all) = (self.widths.len(), self.pictures);
        write!(out, "{shown} of {all} pictures show a notch, so ")?;
        match self.width() {
            0 => write!(out, "it has none."),
            width => write!(out, "it has one, {width} thousandths of the display wide."),
        }
    }
}
