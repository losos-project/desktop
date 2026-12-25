//! A connection to a machine that only root on the host could have made.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

use losos_vm_call::next_ports;
use vsock::{SockaddrLike, VsockAddr};

/// A vsock connection to `cid`:`port` from a port below 1024, which tells
/// the machine root made it. Tries each such port until one is free.
pub(super) fn connect_privileged(cid: u32, port: u32) -> io::Result<vsock::VsockStream> {
    let mut last = io::Error::from(io::ErrorKind::AddrInUse);
    for local in next_ports() {
        // SAFETY: a plain socket call; the fd is owned at once.
        let fd = unsafe { libc::socket(libc::AF_VSOCK, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fd is a fresh socket nothing else owns.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mine = VsockAddr::new(libc::VMADDR_CID_ANY, local);
        // SAFETY: mine is a valid address of the length it gives.
        if unsafe { libc::bind(fd.as_raw_fd(), mine.as_ptr(), mine.len()) } != 0 {
            last = io::Error::last_os_error();
            if last.kind() == io::ErrorKind::AddrInUse {
                continue;
            }
            return Err(last);
        }
        let theirs = VsockAddr::new(cid, port);
        // SAFETY: as above.
        if unsafe { libc::connect(fd.as_raw_fd(), theirs.as_ptr(), theirs.len()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a connected vsock stream socket, handed over whole.
        return Ok(unsafe { vsock::VsockStream::from_raw_fd(std::os::fd::IntoRawFd::into_raw_fd(fd)) });
    }
    Err(last)
}
