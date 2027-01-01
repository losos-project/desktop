use image::{Rgb, RgbImage};

use crate::{notch::Seen, picture::Picture};

/// A drawn laptop, 480 by 300 pixels on white, its lid 400 wide.
struct Drawn(RgbImage);

impl Drawn {
    fn laptop() -> Self {
        let mut drawn = Self(RgbImage::from_pixel(480, 300, Rgb([250; 3])));
        drawn.fill(40, 20, 400, 240, [2, 2, 3]);
        drawn.fill(46, 26, 388, 220, [90, 130, 200]);
        drawn
    }

    fn fill(&mut self, left: u32, top: u32, wide: u32, tall: u32, colour: [u8; 3]) {
        for row in top..top + tall {
            for column in left..left + wide {
                self.0.put_pixel(column, row, Rgb(colour));
            }
        }
    }

    fn seen(&self) -> Seen {
        Picture::of(&self.0).map_or(Seen::Unsure, |picture| Seen::on(&picture))
    }
}

#[test]
fn a_notch_is_measured() {
    let mut laptop = Drawn::laptop();
    laptop.fill(217, 26, 46, 8, [2, 2, 3]);
    // The camera in it.
    laptop.fill(239, 27, 2, 2, [60, 60, 80]);
    let Seen::Notch(width) = laptop.seen() else {
        panic!("{:?}", laptop.seen());
    };
    assert!(width.abs_diff(118) <= 3, "{width}");
}

#[test]
fn a_display_without_one_has_none() {
    assert_eq!(Drawn::laptop().seen(), Seen::None);
}

#[test]
fn what_only_looks_like_one_is_no_notch() {
    // A window in the corner, a dark half, and a dark column.
    for (left, wide, tall) in [(60, 46, 8), (46, 194, 120), (217, 46, 200)] {
        let mut laptop = Drawn::laptop();
        laptop.fill(left, 26, wide, tall, [2, 2, 3]);
        assert!(
            !matches!(laptop.seen(), Seen::Notch(_)),
            "{left}: {:?}",
            laptop.seen()
        );
    }
}

#[test]
fn a_dark_display_and_an_empty_picture_are_unsure() {
    let mut dark = Drawn::laptop();
    dark.fill(46, 26, 388, 220, [4, 4, 5]);
    assert_eq!(dark.seen(), Seen::Unsure);
    let empty = Drawn(RgbImage::from_pixel(480, 300, Rgb([250; 3])));
    assert_eq!(empty.seen(), Seen::Unsure);
    assert!(Picture::read(b"not a picture").is_none());
}
