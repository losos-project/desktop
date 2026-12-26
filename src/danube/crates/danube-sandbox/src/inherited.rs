//! Descriptors this process was started with and knows only by number.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd, AsRawFd, RawFd};

use nix::fcntl::{fcntl, FcntlArg, OFlag};
use nix::unistd::{close, dup3};

/// One of them, which nothing else here uses.
pub(crate) struct Inherited(pub(crate) RawFd);

impl Inherited {
    /// Takes it over as a file, which closes it when dropped.
    ///
    /// # Errors
    /// When the number is not open, or no descriptor is free.
    pub(crate) fn take(self) -> io::Result<File> {
        // A number that is not open must fail here: the duplicate below could
        // get that very number.
        fcntl(self.0, FcntlArg::F_GETFD)?;
        // Safe Rust cannot make a file from a number, but it can put what the
        // number refers to in the place of a descriptor that is ours.
        let ours = io::stderr().as_fd().try_clone_to_owned()?;
        dup3(self.0, ours.as_raw_fd(), OFlag::O_CLOEXEC)?;
        let _ = close(self.0);
        Ok(File::from(ours))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::os::fd::IntoRawFd as _;

    #[test]
    fn what_was_inherited_is_read_and_closed() {
        let (reader, mut writer) = io::pipe().unwrap();
        let mut taken = Inherited(reader.into_raw_fd()).take().unwrap();
        writer.write_all(b"from WebKit").unwrap();
        drop(writer);
        let mut text = String::new();
        taken.read_to_string(&mut text).unwrap();
        assert_eq!(text, "from WebKit");
    }

    #[test]
    fn the_other_end_sees_it_close() {
        let (mut reader, writer) = io::pipe().unwrap();
        let mut taken = Inherited(writer.into_raw_fd()).take().unwrap();
        taken.write_all(b"pid").unwrap();
        // The number itself is closed already, or this would never end.
        drop(taken);
        let mut text = String::new();
        reader.read_to_string(&mut text).unwrap();
        assert_eq!(text, "pid");
    }

    #[test]
    fn a_number_that_is_not_open_is_an_error() {
        let error = Inherited(RawFd::MAX).take().unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::EBADF));
    }
}
