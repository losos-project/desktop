//! The numbers that go with a socket's address, in the types that the
//! kernel's calls take.

use std::io;

/// The size of a `T`, such as a kind of socket address.
pub(crate) fn length_of<T>() -> io::Result<libc::socklen_t> {
    libc::socklen_t::try_from(size_of::<T>()).map_err(io::Error::other)
}

/// An address family, such as `AF_VSOCK`, as an address holds it.
pub(crate) fn family(family: libc::c_int) -> io::Result<libc::sa_family_t> {
    libc::sa_family_t::try_from(family).map_err(io::Error::other)
}
