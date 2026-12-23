//! The connection between the two halves, as either end holds it.

use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use rustix::event::{PollFd, PollFlags, poll};
use vsock::VsockStream;

/// A two-way stream that several threads can hold an end of.
pub trait Link: Read + Write + AsFd + Send + Sync + Sized + 'static {
    /// Another handle on the same connection.
    ///
    /// # Errors
    /// No file descriptor to be had.
    fn twin(&self) -> io::Result<Self>;

    /// Ends the connection for every handle, waking whoever reads from it.
    fn hang_up(&self);

    /// Waits until the other side has hung up, whatever it sent before that
    /// nobody has read yet.
    fn wait_for_hang_up(&self) {
        let mut link = [PollFd::new(self, PollFlags::RDHUP)];
        while poll(&mut link, None) == Err(rustix::io::Errno::INTR) {}
    }
}

impl Link for VsockStream {
    fn twin(&self) -> io::Result<Self> {
        self.try_clone()
    }

    fn hang_up(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

impl Link for UnixStream {
    fn twin(&self) -> io::Result<Self> {
        self.try_clone()
    }

    fn hang_up(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}
