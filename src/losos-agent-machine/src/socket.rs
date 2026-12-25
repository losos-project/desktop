//! The two socket calls that prove who is asking: the uid at the other end of a
//! Unix socket, and a vsock port that only root can call from.

use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

use losos_vm_call::next_ports;
use nix::errno::Errno;
use nix::sys::socket::{
    bind, connect, getsockopt, socket, sockopt::PeerCredentials, AddressFamily, SockFlag, SockType,
};
use vsock::{VsockAddr, VsockStream, VMADDR_CID_ANY};

/// The uid of the process at the other end of `stream`, which the kernel
/// records when it connects.
pub(super) fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    Ok(getsockopt(stream, PeerCredentials)?.uid())
}

/// A vsock connection to `cid:port` from a port under 1024, which only root
/// can bind: how the machine's `launch` knows the host's root sent it.
pub(super) fn connect_reserved(cid: u32, port: u32) -> io::Result<VsockStream> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernel_says_who_connected() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let me = std::fs::metadata("/proc/self").unwrap();
        let me = std::os::unix::fs::MetadataExt::uid(&me);
        assert_eq!(peer_uid(&ours).unwrap(), me);
    }
}
