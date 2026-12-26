//! Copying between two connections, whatever each is made of.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::os::unix::net::UnixStream;

use miette::{IntoDiagnostic, Result};
use vsock::VsockStream;

/// Copies both ways until either side hangs up, then ends both.
pub(super) fn splice(a: &impl Stream, b: &impl Stream) -> Result<()> {
    let (mut a_in, mut a_out) = (a.dup()?, a.dup()?);
    let (mut b_in, mut b_out) = (b.dup()?, b.dup()?);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _ = io::copy(&mut a_in, &mut b_out);
            b_out.end();
            a_in.end();
        });
        let _ = io::copy(&mut b_in, &mut a_out);
        a_out.end();
        b_in.end();
    });
    Ok(())
}

/// A connection `splice` can copy between: vsock or a Unix socket.
pub(super) trait Stream: Read + Write + Send + Sized {
    fn dup(&self) -> Result<Self>;
    fn end(&self);
}

impl Stream for VsockStream {
    fn dup(&self) -> Result<Self> {
        self.try_clone().into_diagnostic()
    }
    fn end(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

impl Stream for UnixStream {
    fn dup(&self) -> Result<Self> {
        self.try_clone().into_diagnostic()
    }
    fn end(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

impl Stream for TcpStream {
    fn dup(&self) -> Result<Self> {
        self.try_clone().into_diagnostic()
    }
    fn end(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}
