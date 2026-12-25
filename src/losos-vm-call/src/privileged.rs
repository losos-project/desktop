//! A connection to a machine that only root on the host could have made.

use std::io;
use std::os::fd::{FromRawFd, OwnedFd};

use losos_vm_call::next_ports;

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
        let addr = |cid: u32, port: u32| {
            let mut addr: libc::sockaddr_vm = unsafe { std::mem::zeroed() };
            addr.svm_family = libc::AF_VSOCK as libc::sa_family_t;
            addr.svm_cid = cid;
            addr.svm_port = port;
            addr
        };
        use std::os::fd::AsRawFd;
        let len = std::mem::size_of::<libc::sockaddr_vm>() as libc::socklen_t;
        let mine = addr(libc::VMADDR_CID_ANY, local);
        // SAFETY: mine is a valid sockaddr_vm of len bytes.
        if unsafe { libc::bind(fd.as_raw_fd(), (&mine as *const libc::sockaddr_vm).cast(), len) }
            != 0
        {
            last = io::Error::last_os_error();
            if last.kind() == io::ErrorKind::AddrInUse {
                continue;
            }
            return Err(last);
        }
        let theirs = addr(cid, port);
        // SAFETY: as above.
        if unsafe {
            libc::connect(fd.as_raw_fd(), (&theirs as *const libc::sockaddr_vm).cast(), len)
        } != 0
        {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a connected vsock stream socket, handed over whole.
        return Ok(unsafe { vsock::VsockStream::from_raw_fd(std::os::fd::IntoRawFd::into_raw_fd(fd)) });
    }
    Err(last)
}
