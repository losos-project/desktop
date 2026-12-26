//! A connection to a machine that only root on the host could have made.

use std::io;
use std::os::fd::AsRawFd;

use losos_vm_call::next_ports;
use nix::errno::Errno;
use nix::sys::socket::{bind, connect, socket, AddressFamily, SockFlag, SockType};
use vsock::{VsockAddr, VsockStream, VMADDR_CID_ANY};

/// A vsock connection to `cid`:`port` from a port below 1024, which tells
/// the machine root made it. Tries each such port until one is free.
pub(super) fn connect_privileged(cid: u32, port: u32) -> io::Result<VsockStream> {
    for local in next_ports() {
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
