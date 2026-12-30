//! Open files that go along with what is said over a socket.

use std::io::{Error, IoSlice, IoSliceMut, Result};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;

use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};

/// A program's input, output and errors.
#[derive(Debug)]
pub struct Files([OwnedFd; 3]);

impl Files {
    pub fn each(self) -> [OwnedFd; 3] {
        self.0
    }

    /// Sends this program's own, with one byte.
    pub fn send(to: &UnixStream) -> Result<()> {
        let (input, output, errors) = (std::io::stdin(), std::io::stdout(), std::io::stderr());
        let files = [input.as_fd(), output.as_fd(), errors.as_fd()];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(3))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        if !control.push(SendAncillaryMessage::ScmRights(&files)) {
            return Err(Error::other("the open files did not fit"));
        }
        sendmsg(to, &[IoSlice::new(&[0])], &mut control, SendFlags::empty())?;
        Ok(())
    }

    pub fn receive(from: &UnixStream) -> Result<Self> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(3))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let mut byte = [0];
        let mut into = [IoSliceMut::new(&mut byte)];
        recvmsg(from, &mut into, &mut control, RecvFlags::CMSG_CLOEXEC)?;
        let mut files = Vec::new();
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(received) = message {
                files.extend(received);
            }
        }
        let files = <[OwnedFd; 3]>::try_from(files);
        files
            .map(Self::from)
            .map_err(|_| Error::other("three open files were expected"))
    }
}

impl From<[OwnedFd; 3]> for Files {
    fn from(files: [OwnedFd; 3]) -> Self {
        Self(files)
    }
}
