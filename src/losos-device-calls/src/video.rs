//! V4L2's calls on a video device apps read from (`linux/videodev2.h`),
//! and v4l2loopback's own event.

use std::fs::File;
use std::io;

use crate::device::{Device, Kind};

mod layout;

use layout::{Format, RawEvent, Request, Subscription};

/// One event a video device had waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    client_usage: Option<u32>,
    pending: u32,
}

impl Event {
    /// For v4l2loopback's client usage event: 1 while an app streams from
    /// the device and 0 once none does. `None` for any other event.
    #[must_use]
    pub fn client_usage(&self) -> Option<u32> {
        self.client_usage
    }

    /// How many more are waiting.
    #[must_use]
    pub fn pending(&self) -> u32 {
        self.pending
    }
}

/// An open video device that a program writes frames to and apps read.
#[derive(Debug)]
pub struct VideoOutput(Device);

impl VideoOutput {
    /// The device `node` is, a /dev/videoN open for writing.
    ///
    /// # Errors
    /// `ENOTTY` when it is not a video device.
    pub fn from_node(node: File) -> io::Result<Self> {
        Kind::Video.check(node).map(Self)
    }

    /// The open device, to write frames to and to wait on.
    #[must_use]
    pub fn file(&self) -> &File {
        self.0.file()
    }

    /// Frames are now `width` times `height` pixels of YUYV in sRGB.
    ///
    /// # Errors
    /// When a frame's size does not fit 32 bits, or the device takes no such
    /// format.
    pub fn set_yuyv(&self, width: u32, height: u32) -> io::Result<()> {
        let mut format = Format::yuyv(width, height).ok_or(io::ErrorKind::InvalidInput)?;
        // SAFETY: a video device's S_FMT takes a v4l2_format, which `Format`
        // is laid out as, and every field is an integer.
        unsafe {
            self.0
                .call(Request::SetFormat as libc::c_ulong, &mut format)
        }
        .map(drop)
    }

    /// Asks a v4l2loopback device for its client usage events, the first of
    /// them at once with how it is now.
    ///
    /// # Errors
    /// When the device has no such event.
    pub fn subscribe_client_usage(&self) -> io::Result<()> {
        let mut subscription = Subscription::client_usage();
        // SAFETY: a video device's SUBSCRIBE_EVENT takes a
        // v4l2_event_subscription, which `Subscription` is laid out as.
        unsafe {
            self.0
                .call(Request::Subscribe as libc::c_ulong, &mut subscription)
        }
        .map(drop)
    }

    /// The next event, waited for on a file opened to block.
    ///
    /// # Errors
    /// When there is none on a file that does not block, or nothing was
    /// subscribed to.
    pub fn next_event(&self) -> io::Result<Event> {
        let mut event = RawEvent::empty();
        // SAFETY: a video device's DQEVENT fills a v4l2_event, which
        // `RawEvent` is laid out as, and any bytes are valid for its
        // integers.
        unsafe { self.0.call(Request::NextEvent as libc::c_ulong, &mut event) }?;
        Ok(Event {
            client_usage: event.client_usage(),
            pending: event.pending(),
        })
    }
}
