//! Open files an app sends along with what it says.

use std::io::{IoSlice, IoSliceMut, Read, Result, Write};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;

use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};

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

    /// Writes `bytes`, and `files` with the first of them.
    pub fn send(to: &UnixStream, bytes: &[u8], files: &[impl AsFd]) -> Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        if files.is_empty() {
            return Write::write_all(&mut &*to, bytes);
        }
        if files.len() > Self::MOST {
            return Err(std::io::Error::other("too many open files for one message"));
        }
        let files: Vec<_> = files.iter().map(AsFd::as_fd).collect();
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(Self::MOST))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        if !control.push(SendAncillaryMessage::ScmRights(&files)) {
            return Err(std::io::Error::other("the open files did not fit"));
        }
        let sent = sendmsg(to, &[IoSlice::new(bytes)], &mut control, SendFlags::empty())?;
        if sent < bytes.len() {
            Write::write_all(&mut &*to, &bytes[sent..])?;
        }
        Ok(())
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
