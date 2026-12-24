//! Open files an app sends along with what it says.

use std::io::{IoSliceMut, Read, Result};
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;

use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, recvmsg};

/// Reads an app's end of a connection and keeps the open files that come
/// with the bytes. They come with the first byte of their message, so who
/// reads one message, and nothing beyond it, has that message's files.
#[derive(Debug)]
pub struct Files<'a> {
    app: &'a UnixStream,
    received: Vec<OwnedFd>,
}

impl<'a> Files<'a> {
    /// The most Linux lets one `sendmsg` pass.
    const MOST: usize = 253;

    pub const fn from(app: &'a UnixStream) -> Self {
        Self {
            app,
            received: Vec::new(),
        }
    }

    /// Those received since this was last called.
    pub fn received(&mut self) -> Vec<OwnedFd> {
        std::mem::take(&mut self.received)
    }
}

impl Read for Files<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(Self::MOST))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let mut into = [IoSliceMut::new(buffer)];
        let read = recvmsg(self.app, &mut into, &mut control, RecvFlags::CMSG_CLOEXEC)?;
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(files) = message {
                self.received.extend(files);
            }
        }
        Ok(read.bytes)
    }
}
