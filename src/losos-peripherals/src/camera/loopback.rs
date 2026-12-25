//! A camera's device on the host: making it, setting its format, writing
//! frames to it, and hearing whether an app reads it.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::time::Duration;

use tracing::warn;

use super::v4l2::{
    ioctl, Event, Format, LoopbackConfig, Subscription, BUF_TYPE_VIDEO_OUTPUT, COLORSPACE_SRGB,
    CTL_ADD, CTL_REMOVE, DQEVENT, EVENT_CLIENT_USAGE, EVENT_SUB_FL_SEND_INITIAL, FIELD_NONE,
    PIX_FMT_YUYV, SUBSCRIBE_EVENT, S_FMT,
};
use super::{HEIGHT, WIDTH};

/// One v4l2loopback device, removed when this is dropped.
pub(super) struct Loopback {
    pub(super) control: File,
    pub(super) nr: i32,
}

impl Loopback {
    pub(super) fn add(label: &str) -> io::Result<Loopback> {
        let control = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/v4l2loopback")?;
        let mut config = LoopbackConfig {
            output_nr: -1,
            unused: -1,
            card_label: [0; 32],
            min_width: 0,
            max_width: 0,
            min_height: 0,
            max_height: 0,
            max_buffers: 0,
            max_openers: 0,
            debug: 0,
            // Exclusive capabilities: a capture device once it has a frame.
            announce_all_caps: 0,
        };
        config.card_label[..label.len()].copy_from_slice(label.as_bytes());
        let nr = ioctl(&control, CTL_ADD, &raw mut config)?;
        Ok(Loopback { control, nr })
    }

    pub(super) fn path(&self) -> PathBuf {
        format!("/dev/video{}", self.nr).into()
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        let r = unsafe { libc::ioctl(self.control.as_raw_fd(), CTL_REMOVE as _, self.nr) };
        if r < 0 {
            warn!(nr = self.nr, error = %io::Error::last_os_error(), "cannot remove a camera");
        }
    }
}

pub(super) fn set_format(video: &File) -> io::Result<()> {
    let mut format = Format {
        kind: BUF_TYPE_VIDEO_OUTPUT,
        _pad: 0,
        width: WIDTH,
        height: HEIGHT,
        pixelformat: PIX_FMT_YUYV,
        field: FIELD_NONE,
        bytesperline: WIDTH * 2,
        sizeimage: WIDTH * HEIGHT * 2,
        colorspace: COLORSPACE_SRGB,
        rest: [0; 5],
        _union: [0; 200 - 48],
    };
    ioctl(video, S_FMT, &raw mut format).map(drop)
}

pub(super) fn subscribe(video: &File) -> io::Result<()> {
    let mut sub = Subscription {
        kind: EVENT_CLIENT_USAGE,
        id: 0,
        flags: EVENT_SUB_FL_SEND_INITIAL,
        reserved: [0; 5],
    };
    ioctl(video, SUBSCRIBE_EVENT, &raw mut sub).map(drop)
}

/// Writes one frame to the device, which is one write: v4l2loopback takes
/// each as a frame, cut to a frame's size.
pub(super) fn show(mut video: &File, frame: &[u8]) -> io::Result<()> {
    video.write(frame).map(drop)
}

/// Waits up to `wait` for the usage events, and says whether an app now
/// streams from the device, or nothing if no event came.
pub(super) fn used(video: &File, wait: Duration) -> io::Result<Option<bool>> {
    let mut poll = libc::pollfd {
        fd: video.as_raw_fd(),
        events: libc::POLLPRI,
        revents: 0,
    };
    let wait = libc::c_int::try_from(wait.as_millis()).unwrap_or(libc::c_int::MAX);
    let n = unsafe { libc::poll(&raw mut poll, 1, wait) };
    if n < 0 {
        let e = io::Error::last_os_error();
        return if e.kind() == io::ErrorKind::Interrupted {
            Ok(None)
        } else {
            Err(e)
        };
    }
    let mut last = None;
    if poll.revents & libc::POLLPRI != 0 {
        // Every event queued, the newest count being the one that holds.
        // DQEVENT waits for one on a blocking file, so it stops at the
        // last, which says none are left.
        loop {
            let mut event: Event = unsafe { std::mem::zeroed() };
            ioctl(video, DQEVENT, &raw mut event)?;
            if event.kind == EVENT_CLIENT_USAGE {
                last = Some(event.data[0] > 0);
            }
            if event.pending == 0 {
                break;
            }
        }
    }
    Ok(last)
}
