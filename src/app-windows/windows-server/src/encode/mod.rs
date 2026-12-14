//! H.264 from `OpenH264`, in its screen content mode, one picture in and the
//! Annex B bytes of that picture out, which is what the protocol carries.
//! No reordering and no lookahead, so each picture comes out as soon as it
//! is coded.

mod nal;

use openh264::encoder::{
    BitRate, Encoder as Coder, EncoderConfig, FrameRate, FrameType, IntraFramePeriod,
    RateControlMode, UsageType,
};
use openh264::formats::{BgraSliceU8, YUVBuffer};
use openh264::OpenH264API;

pub use nal::Annex;

/// An encoded picture.
pub struct Picture {
    pub data: Vec<u8>,
    pub keyframe: bool,
}

/// Encodes one window's pictures, all of one size.
pub struct Encoder {
    coder: Coder,
    pub width: u32,
    pub height: u32,
    yuv: YUVBuffer,
    cropped: Vec<u8>,
}

impl Encoder {
    /// An encoder for pictures of this size, less a pixel if it is odd.
    ///
    /// # Errors
    ///
    /// When `OpenH264` refuses the size.
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        let (width, height) = (width & !1, height & !1);
        let config = EncoderConfig::new()
            .usage_type(UsageType::ScreenContentRealTime)
            .rate_control_mode(RateControlMode::Bitrate)
            .bitrate(BitRate::from_bps(12_000_000))
            .max_frame_rate(FrameRate::from_hz(30.0))
            .skip_frames(false)
            .intra_frame_period(IntraFramePeriod::from_num_frames(900));
        let coder = Coder::with_api_config(OpenH264API::from_source(), config)
            .map_err(|e| format!("starting the H.264 encoder: {e}"))?;
        Ok(Encoder {
            coder,
            width,
            height,
            yuv: YUVBuffer::new(width as usize, height as usize),
            cropped: Vec::new(),
        })
    }

    /// Makes the next picture a keyframe.
    pub fn force_keyframe(&mut self) {
        self.coder.force_intra_frame();
    }

    /// Encodes one BGRA picture `width` wide, less a row or column if odd.
    ///
    /// # Errors
    ///
    /// When `OpenH264` fails to code the picture.
    pub fn encode(&mut self, bgra: &[u8], width: u32) -> Result<Option<Picture>, String> {
        let (w, h) = (self.width as usize, self.height as usize);
        let source = if width as usize == w {
            &bgra[..w * h * 4]
        } else {
            self.cropped.clear();
            for row in bgra.chunks_exact(width as usize * 4).take(h) {
                self.cropped.extend_from_slice(&row[..w * 4]);
            }
            &self.cropped
        };
        self.yuv.read_bgra8(BgraSliceU8::new(source, (w, h)));
        let stream = self
            .coder
            .encode(&self.yuv)
            .map_err(|e| format!("encoding: {e}"))?;
        let keyframe = matches!(stream.frame_type(), FrameType::IDR | FrameType::I);
        let data = stream.to_vec();
        Ok((!data.is_empty()).then_some(Picture { data, keyframe }))
    }
}
