//! The numbers and structs of V4L2's calls, as C lays them out.

use std::mem::size_of;

/// `VIDIOC_S_FMT`, `VIDIOC_SUBSCRIBE_EVENT` and `VIDIOC_DQEVENT`, for this
/// 64-bit layout of their structs.
#[derive(Clone, Copy)]
#[repr(u32)]
pub(super) enum Request {
    SetFormat = 0xc0d0_5605,
    Subscribe = 0x4020_565a,
    NextEvent = 0x8088_5659,
}

/// What an output's format says: `V4L2_BUF_TYPE_VIDEO_OUTPUT`,
/// `V4L2_FIELD_NONE` and `V4L2_COLORSPACE_SRGB`.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Frame {
    Output = 2,
    NoFields = 1,
    Srgb = 8,
}

/// What a subscription says: `V4L2_EVENT_SUB_FL_SEND_INITIAL`, and
/// v4l2loopback's `V4L2_EVENT_PRI_CLIENT_USAGE`, which is
/// `V4L2_EVENT_PRIVATE_START` plus its offset plus one.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Subscribe {
    SendInitial = 1,
    ClientUsage = 0x0800_0000 + 0x08e0_0000 + 1,
}

/// struct `v4l2_format` with the `v4l2_pix_format` of its union, which is
/// padded to 200 bytes and aligned for the pointers of its other members.
#[repr(C)]
pub(super) struct Format {
    kind: u32,
    _pad: u32,
    width: u32,
    height: u32,
    pixelformat: u32,
    field: u32,
    bytesperline: u32,
    sizeimage: u32,
    colorspace: u32,
    rest: [u32; 5],
    _union: [u8; 200 - 48],
}

impl Format {
    /// Frames of `width` times `height` pixels of YUYV; `None` when their
    /// size does not fit.
    pub(super) fn yuyv(width: u32, height: u32) -> Option<Self> {
        const { assert!(size_of::<Format>() == 208) }
        let bytesperline = width.checked_mul(2)?;
        Some(Self {
            kind: Frame::Output as u32,
            _pad: 0,
            width,
            height,
            pixelformat: u32::from_le_bytes(*b"YUYV"),
            field: Frame::NoFields as u32,
            bytesperline,
            sizeimage: bytesperline.checked_mul(height)?,
            colorspace: Frame::Srgb as u32,
            rest: [0; 5],
            _union: [0; 200 - 48],
        })
    }
}

/// struct `v4l2_event_subscription`.
#[repr(C)]
pub(super) struct Subscription {
    kind: u32,
    id: u32,
    flags: u32,
    reserved: [u32; 5],
}

impl Subscription {
    /// v4l2loopback's client usage events, with one at once for how it is
    /// now.
    pub(super) fn client_usage() -> Self {
        const { assert!(size_of::<Subscription>() == 32) }
        Self {
            kind: Subscribe::ClientUsage as u32,
            id: 0,
            flags: Subscribe::SendInitial as u32,
            reserved: [0; 5],
        }
    }
}

/// struct `v4l2_event`.
#[derive(Default)]
#[repr(C)]
pub(super) struct RawEvent {
    kind: u32,
    _pad: u32,
    data: [u32; 16],
    pending: u32,
    sequence: u32,
    timestamp: [i64; 2],
    id: u32,
    reserved: [u32; 8],
    _end: u32,
}

impl RawEvent {
    /// A struct for the kernel to fill.
    pub(super) fn empty() -> Self {
        const { assert!(size_of::<RawEvent>() == 136) }
        Self::default()
    }

    /// The client usage it tells of, if it is that event of v4l2loopback's.
    pub(super) fn client_usage(&self) -> Option<u32> {
        (self.kind == Subscribe::ClientUsage as u32).then_some(self.data[0])
    }

    /// How many more events are waiting.
    pub(super) fn pending(&self) -> u32 {
        self.pending
    }
}

#[cfg(test)]
mod tests;
