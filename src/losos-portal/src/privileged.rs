//! The connection only root can make, which `serve` takes requests from.

use std::io;
use std::os::fd::AsRawFd;

use nix::errno::Errno;
use nix::sys::socket::{bind, connect, socket, AddressFamily, SockFlag, SockType};
use vsock::{VsockAddr, VsockStream, VMADDR_CID_ANY};

use crate::PRIVILEGED_PORTS;

/// A vsock connection to `cid`:`port` from a port below 1024, which tells
/// the other end root made it. Tries each such port until one is free.
///
/// # Errors
/// If none is free, or nothing listens at the other end.
pub fn connect_privileged(cid: u32, port: u32) -> io::Result<VsockStream> {
    for local in PRIVILEGED_PORTS.rev() {
        let ours = socket(
            AddressFamily::Vsock,
            SockType::Stream,
            SockFlag::SOCK_CLOEXEC,
            None,
        )?;
        match bind(ours.as_raw_fd(), &VsockAddr::new(VMADDR_CID_ANY, local)) {
            Ok(()) => {}
            Err(Errno::EADDRINUSE) => continue,
            Err(e) => return Err(e.into()),
        }
        connect(ours.as_raw_fd(), &VsockAddr::new(cid, port))?;
        return Ok(ours.into());
    }
    Err(Errno::EADDRINUSE.into())
}
