//! Making one ioctl, on a device that knows it.

use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};

/// A kind of character device, by the major number Linux gives it
/// (Documentation/admin-guide/devices.txt).
#[derive(Clone, Copy)]
#[repr(u32)]
pub(crate) enum Kind {
    Video = 81,
    Usb = 189,
}

impl Kind {
    /// `file`, unless it is not a device of this kind: then the error the
    /// kernel gives for an ioctl a device does not know. Another driver
    /// could read the same number as a call that writes more.
    pub(crate) fn check(self, file: File) -> io::Result<Device> {
        let metadata = file.metadata()?;
        if metadata.file_type().is_char_device() && libc::major(metadata.rdev()) == self as _ {
            Ok(Device(file))
        } else {
            Err(io::Error::from_raw_os_error(libc::ENOTTY))
        }
    }
}

/// An open device file.
#[derive(Debug)]
pub(crate) struct Device(File);

impl Device {
    /// `file`, which its opener says is the device it means.
    pub(crate) fn known(file: File) -> Self {
        Self(file)
    }

    /// The open file.
    pub(crate) fn file(&self) -> &File {
        &self.0
    }

    /// Makes the ioctl `request` with a pointer to `arg`.
    ///
    /// # Safety
    /// This device must read `request` as the ioctl whose argument is a `T`,
    /// and `T` must be valid for any bytes the kernel writes to it.
    pub(crate) unsafe fn call<T>(
        &self,
        request: libc::c_ulong,
        arg: &mut T,
    ) -> io::Result<libc::c_int> {
        let arg = std::ptr::from_mut(arg);
        // SAFETY: `arg` is a live, exclusive `T`, and the caller says that the
        // kernel takes this request's argument as one.
        Self::done(unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, arg) })
    }

    /// Makes the ioctl `request` with the number `value` itself.
    ///
    /// # Safety
    /// This device must read `request` as an ioctl that takes a number and
    /// no pointer.
    pub(crate) unsafe fn call_with(
        &self,
        request: libc::c_ulong,
        value: libc::c_int,
    ) -> io::Result<libc::c_int> {
        // SAFETY: the caller says that the kernel takes a number here.
        Self::done(unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, value) })
    }

    /// What an ioctl returned, or the error it set.
    fn done(returned: libc::c_int) -> io::Result<libc::c_int> {
        if returned < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(returned)
        }
    }
}
