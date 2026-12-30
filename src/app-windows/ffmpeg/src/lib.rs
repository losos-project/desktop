//! H.264 to pixels, through FFmpeg: on the GPU's video decoder through
//! VA-API where the host has one, in software otherwise, then converted to
//! the 32-bit BGRX a Wayland shared-memory buffer holds. The caller learns a
//! picture's size before it hands over a buffer.

mod h264;

// The module `ffi`, which build.rs writes from the headers.
include!(concat!(env!("OUT_DIR"), "/ffmpeg.rs"));

pub use h264::{Decoded, Kept, H264};
