//! A camera's device on the host: making it, setting its format, writing
//! frames to it, and hearing whether an app reads it.

use std::io::{self, Write};
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::time::Duration;

use losos_device_calls::{LoopbackControl, VideoOutput};
use nix::errno::Errno;
use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use tracing::warn;

use super::{HEIGHT, WIDTH};

/// One v4l2loopback device, removed when this is dropped.
pub(super) struct Loopback {
    pub(super) control: LoopbackControl,
    pub(super) nr: i32,
}

impl Loopback {
    pub(super) fn add(label: &str) -> io::Result<Loopback> {
        let control = LoopbackControl::open()?;
        let nr = control.add(label)?;
        Ok(Loopback { control, nr })
    }

    pub(super) fn path(&self) -> PathBuf {
        format!("/dev/video{}", self.nr).into()
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        if let Err(error) = self.control.remove(self.nr) {
            warn!(nr = self.nr, %error, "cannot remove a camera");
        }
    }
}

pub(super) fn set_format(video: &VideoOutput) -> io::Result<()> {
    video.set_yuyv(WIDTH, HEIGHT)
}

pub(super) fn subscribe(video: &VideoOutput) -> io::Result<()> {
    video.subscribe_client_usage()
}

/// Writes one frame to the device, which is one write: v4l2loopback takes
/// each as a frame, cut to a frame's size.
pub(super) fn show(video: &VideoOutput, frame: &[u8]) -> io::Result<()> {
    video.file().write(frame).map(drop)
}

/// Waits up to `wait` for the usage events, and says whether an app now
/// streams from the device, or nothing if no event came.
pub(super) fn used(video: &VideoOutput, wait: Duration) -> io::Result<Option<bool>> {
    let mut polled = [PollFd::new(video.file().as_fd(), PollFlags::POLLPRI)];
    match poll(
        &mut polled,
        PollTimeout::try_from(wait).unwrap_or(PollTimeout::MAX),
    ) {
        Err(Errno::EINTR) => return Ok(None),
        result => result?,
    };
    let mut last = None;
    if polled[0]
        .revents()
        .is_some_and(|events| events.contains(PollFlags::POLLPRI))
    {
        // Every event queued, the newest count being the one that holds.
        // DQEVENT waits for one on a blocking file, so it stops at the
        // last, which says none are left.
        loop {
            let event = video.next_event()?;
            if let Some(apps) = event.client_usage() {
                last = Some(apps > 0);
            }
            if event.pending() == 0 {
                break;
            }
        }
    }
    Ok(last)
}
