use openh264::{
    encoder::Encoder,
    formats::{RgbSliceU8, YUVBuffer},
};

use super::Picture;

/// Video of a window with a dark corner, or with nothing.
pub struct Video;

impl Video {
    pub fn of(drawn: bool) -> Vec<u8> {
        let (width, height) = (320, 240);
        let mut pixels = vec![250_u8; width * height * 3];
        if drawn {
            for row in pixels.chunks_mut(width * 3).take(40) {
                row[..120].fill(20);
            }
        }
        let picture = YUVBuffer::from_rgb8_source(RgbSliceU8::new(&pixels, (width, height)));
        let mut encoder = Encoder::new().expect("an encoder");
        encoder.encode(&picture).expect("a picture").to_vec()
    }
}

#[test]
fn one_colour_is_nothing() {
    let mut picture = Picture::new().expect("a decoder");
    assert!(!picture.is_drawn());
    picture.take(&Video::of(false)).expect("a picture");
    assert!(!picture.is_drawn());
    picture.take(&Video::of(true)).expect("a picture");
    assert!(picture.is_drawn());
    assert_eq!(picture.size, (320, 240));
}
