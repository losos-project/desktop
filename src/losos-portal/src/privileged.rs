//! The connection only root can make, which `serve` takes requests from.

use std::io;
use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd};

use crate::PRIVILEGED_PORTS;

/// A vsock connection to `cid`:`port` from a port below 1024, which tells
/// the other end root made it. Tries each such port until one is free.
pub fn connect_privileged(cid: u32, port: u32) -> io::Result<vsock::VsockStream> {
    use std::os::fd::AsRawFd;
    let address = |cid: u32, port: u32| {
        // SAFETY: sockaddr_vm is plain data; zero is valid for every field.
        let mut address: libc::sockaddr_vm = unsafe { std::mem::zeroed() };
        address.svm_family = libc::AF_VSOCK as libc::sa_family_t;
        address.svm_cid = cid;
        address.svm_port = port;
        address
    };
    let len = std::mem::size_of::<libc::sockaddr_vm>() as libc::socklen_t;
    let mut last = io::Error::from(io::ErrorKind::AddrInUse);
    for local in PRIVILEGED_PORTS.rev() {
        // SAFETY: a plain socket call; the fd is owned at once.
        let fd = unsafe { libc::socket(libc::AF_VSOCK, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fd is a fresh socket nothing else owns.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mine = address(libc::VMADDR_CID_ANY, local);
        // SAFETY: mine is a valid sockaddr_vm of len bytes.
        if unsafe {
            libc::bind(
                fd.as_raw_fd(),
                (&mine as *const libc::sockaddr_vm).cast(),
                len,
            )
        } != 0
        {
            last = io::Error::last_os_error();
            if last.kind() == io::ErrorKind::AddrInUse {
                continue;
            }
            return Err(last);
        }
        let theirs = address(cid, port);
        // SAFETY: as above.
        if unsafe {
            libc::connect(
                fd.as_raw_fd(),
                (&theirs as *const libc::sockaddr_vm).cast(),
                len,
            )
        } != 0
        {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a connected vsock stream socket, handed over whole.
        return Ok(unsafe { vsock::VsockStream::from_raw_fd(fd.into_raw_fd()) });
    }
    Err(last)
}
