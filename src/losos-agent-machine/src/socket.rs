//! The two socket calls that prove who is asking: the uid at the other end of a
//! Unix socket, and a vsock port that only root can call from.

use std::io;
use std::os::fd::{FromRawFd, RawFd};

use vsock::{VsockStream, VMADDR_CID_ANY};

/// The uid of the process at the other end of the Unix socket `fd`, which
/// the kernel records when it connects.
pub(super) fn peer_uid(fd: RawFd) -> io::Result<u32> {
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: cred and len are a valid buffer for SO_PEERCRED and its size.
    let result = unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    if result == 0 {
        Ok(cred.uid)
    } else {
        Err(io::Error::last_os_error())
    }
}

/// A vsock connection to `cid:port` from a port under 1024, which only root
/// can bind: how the machine's `launch` knows the host's root sent it.
pub(super) fn connect_reserved(cid: u32, port: u32) -> io::Result<VsockStream> {
    for local in (600..1024).rev() {
        // SAFETY: plain socket calls on a descriptor this function owns
        // until it hands it to VsockStream or closes it.
        unsafe {
            let fd = libc::socket(libc::AF_VSOCK, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            let address = |cid: u32, port: u32| {
                let mut address: libc::sockaddr_vm = std::mem::zeroed();
                address.svm_family = libc::AF_VSOCK as libc::sa_family_t;
                address.svm_cid = cid;
                address.svm_port = port;
                address
            };
            let size = std::mem::size_of::<libc::sockaddr_vm>() as libc::socklen_t;
            let from = address(VMADDR_CID_ANY, local);
            if libc::bind(fd, (&from as *const libc::sockaddr_vm).cast(), size) != 0 {
                let error = io::Error::last_os_error();
                libc::close(fd);
                if error.raw_os_error() == Some(libc::EADDRINUSE) {
                    continue;
                }
                return Err(error);
            }
            let to = address(cid, port);
            if libc::connect(fd, (&to as *const libc::sockaddr_vm).cast(), size) != 0 {
                let error = io::Error::last_os_error();
                libc::close(fd);
                return Err(error);
            }
            return Ok(VsockStream::from_raw_fd(fd));
        }
    }
    Err(io::Error::from_raw_os_error(libc::EADDRINUSE))
}
