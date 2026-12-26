//! What the kernel takes: V4L2's and v4l2loopback's ioctls, and their
//! structs as C lays them out.

use std::io;
use std::os::fd::AsRawFd;

/// From v4l2loopback.h: _IOW('~', 1, struct `v4l2_loopback_config`) and
/// _IOW('~', 2, __u32), whose argument is passed by value.
pub(super) const CTL_ADD: libc::c_ulong = 0x4048_7e01;
pub(super) const CTL_REMOVE: libc::c_ulong = 0x4004_7e02;
/// From linux/videodev2.h, for this 64-bit layout of their structs:
/// `VIDIOC_S_FMT`, `VIDIOC_SUBSCRIBE_EVENT` and `VIDIOC_DQEVENT`.
pub(super) const S_FMT: libc::c_ulong = 0xc0d0_5605;
pub(super) const SUBSCRIBE_EVENT: libc::c_ulong = 0x4020_565a;
pub(super) const DQEVENT: libc::c_ulong = 0x8088_5659;
pub(super) const BUF_TYPE_VIDEO_OUTPUT: u32 = 2;
pub(super) const PIX_FMT_YUYV: u32 = u32::from_le_bytes(*b"YUYV");
pub(super) const FIELD_NONE: u32 = 1;
pub(super) const COLORSPACE_SRGB: u32 = 8;
pub(super) const EVENT_SUB_FL_SEND_INITIAL: u32 = 1;
/// v4l2loopback's `V4L2_EVENT_PRI_CLIENT_USAGE`: `V4L2_EVENT_PRIVATE_START`
/// plus its offset plus one. Its payload's first word is 1 while an app
/// streams from the device and 0 once none does.
pub(super) const EVENT_CLIENT_USAGE: u32 = 0x0800_0000 + 0x08e0_0000 + 1;

#[repr(C)]
pub(super) struct LoopbackConfig {
    pub(super) output_nr: i32,
    pub(super) unused: i32,
    pub(super) card_label: [u8; 32],
    pub(super) min_width: u32,
    pub(super) max_width: u32,
    pub(super) min_height: u32,
    pub(super) max_height: u32,
    pub(super) max_buffers: i32,
    pub(super) max_openers: i32,
    pub(super) debug: i32,
    pub(super) announce_all_caps: i32,
}

/// struct `v4l2_format` with the `v4l2_pix_format` of its union, which is
/// padded to 200 bytes and aligned for the pointers of its other members.
#[repr(C)]
pub(super) struct Format {
    pub(super) kind: u32,
    pub(super) _pad: u32,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pixelformat: u32,
    pub(super) field: u32,
    pub(super) bytesperline: u32,
    pub(super) sizeimage: u32,
    pub(super) colorspace: u32,
    pub(super) rest: [u32; 5],
    pub(super) _union: [u8; 200 - 48],
}

#[repr(C)]
pub(super) struct Subscription {
    pub(super) kind: u32,
    pub(super) id: u32,
    pub(super) flags: u32,
    pub(super) reserved: [u32; 5],
}

#[derive(Default)]
#[repr(C)]
pub(super) struct Event {
    pub(super) kind: u32,
    _pad: u32,
    pub(super) data: [u32; 16],
    pub(super) pending: u32,
    sequence: u32,
    timestamp: [i64; 2],
    id: u32,
    reserved: [u32; 8],
    _end: u32,
}

const _: () = assert!(std::mem::size_of::<LoopbackConfig>() == 72);
const _: () = assert!(std::mem::size_of::<Format>() == 208);
const _: () = assert!(std::mem::size_of::<Subscription>() == 32);
const _: () = assert!(std::mem::size_of::<Event>() == 136);

pub(super) fn ioctl<T>(
    fd: &impl AsRawFd,
    request: libc::c_ulong,
    arg: *mut T,
) -> io::Result<libc::c_int> {
    let r = unsafe { libc::ioctl(fd.as_raw_fd(), request as _, arg) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(r)
    }
}
