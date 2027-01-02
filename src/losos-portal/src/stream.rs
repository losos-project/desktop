//! A connection the relay or `serve` has, whichever listener it came to.

use std::io::{self, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// A stream any of the listeners gives.
pub(crate) trait Stream: Read + Write + AsFd + Send + Sized + 'static {
    fn try_clone(&self) -> io::Result<Self>;
    fn shutdown(&self);
    /// How long a read waits; `None` for as long as it takes.
    fn wait_at_most(&self, time: Option<Duration>);
    /// Another hold on it, for a program to have as its own.
    fn hold(&self) -> io::Result<OwnedFd> {
        self.as_fd().try_clone_to_owned()
    }
}

impl Stream for UnixStream {
    fn try_clone(&self) -> io::Result<Self> {
        UnixStream::try_clone(self)
    }
    fn shutdown(&self) {
        let _ = UnixStream::shutdown(self, std::net::Shutdown::Both);
    }
    fn wait_at_most(&self, time: Option<Duration>) {
        let _ = self.set_read_timeout(time);
    }
}

impl Stream for vsock::VsockStream {
    fn try_clone(&self) -> io::Result<Self> {
        vsock::VsockStream::try_clone(self)
    }
    fn shutdown(&self) {
        let _ = vsock::VsockStream::shutdown(self, std::net::Shutdown::Both);
    }
    fn wait_at_most(&self, time: Option<Duration>) {
        let _ = self.set_read_timeout(time);
    }
}
