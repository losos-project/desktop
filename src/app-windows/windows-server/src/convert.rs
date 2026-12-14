//! Pictures as H.264 wants them: windows are captured as BGRA, the encoder
//! takes NV12 (a plane of brightness, then one of blue and red differences
//! at half the width and height), in BT.709 and limited range, as the
//! client's decoder expects ("The guest encodes in BT.709, as screens are").
//!
//! Plain arithmetic on bytes, so it is tested on any system.

/// A rectangle of a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crop {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Crop {
    /// The part of a `width` by `height` picture that is `self`, made even
    /// in both directions because 4:2:0 video needs it, and kept inside the
    /// picture. `None` when nothing is left.
    pub fn fit(self, width: usize, height: usize) -> Option<Crop> {
        let x = self.x.min(width);
        let y = self.y.min(height);
        let w = self.width.min(width - x) & !1;
        let h = self.height.min(height - y) & !1;
        (w >= 2 && h >= 2).then_some(Crop {
            x,
            y,
            width: w,
            height: h,
        })
    }
}

/// Converts `crop` of a BGRA picture whose rows are `stride` bytes apart to
/// NV12. `crop` has to be even and inside the picture ([`Crop::fit`]).
pub fn bgra_to_nv12(bgra: &[u8], stride: usize, crop: Crop, out: &mut Vec<u8>) {
    let Crop {
        x,
        y,
        width,
        height,
    } = crop;
    debug_assert!(width % 2 == 0 && height % 2 == 0);
    out.clear();
    out.resize(width * height * 3 / 2, 0);
    let (luma, chroma) = out.split_at_mut(width * height);
    for row in (0..height).step_by(2) {
        let top = &bgra[(y + row) * stride + x * 4..][..width * 4];
        let bottom = &bgra[(y + row + 1) * stride + x * 4..][..width * 4];
        for col in (0..width).step_by(2) {
            let mut sum = [0i32; 3];
            for (r, line) in [top, bottom].into_iter().enumerate() {
                for c in 0..2 {
                    let p = &line[(col + c) * 4..];
                    let (b, g, rd) = (p[0] as i32, p[1] as i32, p[2] as i32);
                    luma[(row + r) * width + col + c] =
                        (((47 * rd + 157 * g + 16 * b + 128) >> 8) + 16) as u8;
                    sum[0] += rd;
                    sum[1] += g;
                    sum[2] += b;
                }
            }
            let (r, g, b) = ((sum[0] + 2) >> 2, (sum[1] + 2) >> 2, (sum[2] + 2) >> 2);
            let at = (row / 2) * width + col;
            chroma[at] = (((-26 * r - 86 * g + 112 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
            chroma[at + 1] = (((112 * r - 102 * g - 10 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: usize, height: usize, b: u8, g: u8, r: u8) -> Vec<u8> {
        (0..width * height).flat_map(|_| [b, g, r, 255]).collect()
    }

    #[test]
    fn black_and_white_are_limited_range() {
        let mut out = Vec::new();
        let crop = Crop {
            x: 0,
            y: 0,
            width: 4,
            height: 2,
        };
        bgra_to_nv12(&solid(4, 2, 0, 0, 0), 16, crop, &mut out);
        assert_eq!(&out[..8], &[16; 8]);
        assert_eq!(&out[8..], &[128; 4]);
        bgra_to_nv12(&solid(4, 2, 255, 255, 255), 16, crop, &mut out);
        assert_eq!(&out[..8], &[235; 8]);
        assert_eq!(&out[8..], &[128; 4]);
    }

    #[test]
    fn red_has_high_cr_and_blue_high_cb() {
        let mut out = Vec::new();
        let crop = Crop {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        };
        bgra_to_nv12(&solid(2, 2, 0, 0, 255), 8, crop, &mut out);
        assert!(out[4] < 128 && out[5] > 200, "{out:?}");
        bgra_to_nv12(&solid(2, 2, 255, 0, 0), 8, crop, &mut out);
        assert!(out[4] > 200 && out[5] < 128, "{out:?}");
    }

    #[test]
    fn a_crop_reads_only_its_part_of_a_padded_picture() {
        // A 4x4 picture with 8 bytes of padding on each row; only the
        // lower right 2x2 is white.
        let stride = 24;
        let mut picture = vec![0u8; stride * 4];
        for row in 2..4 {
            for col in 2..4 {
                picture[row * stride + col * 4..][..4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let mut out = Vec::new();
        let crop = Crop {
            x: 2,
            y: 2,
            width: 2,
            height: 2,
        };
        bgra_to_nv12(&picture, stride, crop, &mut out);
        assert_eq!(&out[..4], &[235; 4]);
    }

    #[test]
    fn fit_makes_even_and_keeps_inside() {
        let crop = Crop {
            x: 7,
            y: 0,
            width: 100,
            height: 101,
        };
        assert_eq!(
            crop.fit(20, 50),
            Some(Crop {
                x: 7,
                y: 0,
                width: 12,
                height: 50
            })
        );
        assert_eq!(
            Crop {
                x: 19,
                y: 0,
                width: 5,
                height: 5
            }
            .fit(20, 50),
            None
        );
    }
}
