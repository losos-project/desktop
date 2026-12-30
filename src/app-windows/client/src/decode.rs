//! One window's video to pictures, and the memory both take. FFmpeg itself
//! is behind the app-windows-ffmpeg crate.

use app_windows_ffmpeg::{Decoded, H264};

use crate::frames::memory::{Memory, Share};
use crate::frames::Picture;

/// One window's decoder. Every picture of a window depends on the ones
/// before it back to a keyframe, so each window has its own.
pub struct Decoder {
    ffmpeg: H264,
    memory: Memory,
    /// What the pictures FFmpeg keeps to decode the next against take.
    kept: Option<Share>,
}

impl Decoder {
    /// A decoder, on the GPU when `hardware` is asked for and VA-API opens.
    pub fn new(hardware: bool, memory: Memory) -> Result<Self, String> {
        Ok(Decoder {
            ffmpeg: H264::open(hardware)?,
            memory,
            kept: None,
        })
    }

    /// Whether pictures are decoded on the GPU.
    pub fn on_gpu(&self) -> bool {
        self.ffmpeg.on_gpu()
    }

    /// Decodes one message's worth of H.264, and returns the picture it
    /// completes, if it completes one.
    pub fn decode(&mut self, data: &[u8]) -> Result<Option<Picture>, String> {
        let decoded = self.take_in(data);
        // Also after a failure: FFmpeg may have kept a damaged picture.
        self.count_kept()?;
        decoded
    }

    /// Counts what FFmpeg keeps between pictures. When there is no room for
    /// them they go, and decoding starts again from a keyframe.
    fn count_kept(&mut self) -> Result<(), String> {
        let kept = self.ffmpeg.kept();
        let (width, height) = (kept.width(), kept.height());
        // Beside each FFmpeg keeps its motion, half a byte for each pixel.
        let motion = i64::from(width) * i64::from(height) / 2;
        let bytes =
            (i64::from(kept.picture_bytes()) + motion).saturating_mul(kept.pictures().into());
        let bytes = usize::try_from(bytes).unwrap_or(0);
        self.kept = None;
        self.kept = self.memory.reserve(bytes);
        if self.kept.is_none() {
            *self = Decoder::new(self.on_gpu(), self.memory.clone())?;
            return Err(format!("no memory left to decode {width}x{height}"));
        }
        Ok(())
    }

    fn take_in(&mut self, data: &[u8]) -> Result<Option<Picture>, String> {
        self.ffmpeg.send(data)?;
        let mut latest = None;
        while let Some(decoded) = self.ffmpeg.receive()? {
            latest = Self::keep(&self.memory, decoded)?;
        }
        Ok(latest)
    }

    /// The picture FFmpeg has just decoded, or nothing when there is no
    /// memory left to keep it: the next one is tried again.
    fn keep(memory: &Memory, decoded: Decoded<'_>) -> Result<Option<Picture>, String> {
        let (width, height, stride) = (decoded.width(), decoded.height(), decoded.stride());
        let size = decoded.buffer_len();
        let Some(share) = memory.reserve(size) else {
            eprintln!("app-windows: no memory left for a picture of {width}x{height}");
            return Ok(None);
        };
        let mut pixels = vec![0u8; size];
        decoded.write_bgrx(&mut pixels)?;
        // Without the spare row.
        pixels.truncate(stride * height as usize);
        Ok(Some(Picture {
            width,
            height,
            stride,
            pixels,
            _share: share,
        }))
    }
}
