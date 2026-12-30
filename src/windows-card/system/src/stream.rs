use std::fs::OpenOptions;
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::OwnedHandle;
use std::ptr;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, GetLastError};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile, WriteFile};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use crate::handle::Handle;

/// A pipe or a port. One thread can read while another writes.
#[derive(Debug)]
pub struct Stream {
    file: OwnedHandle,
    reading: Mutex<OwnedHandle>,
    writing: Mutex<OwnedHandle>,
}

impl Stream {
    /// # Errors
    /// If Windows has no more events to give.
    pub(crate) fn new(file: OwnedHandle) -> io::Result<Self> {
        Ok(Self {
            file,
            reading: Mutex::new(Handle::event()?),
            writing: Mutex::new(Handle::event()?),
        })
    }

    /// Opens the serial port that QEMU calls `name`.
    ///
    /// # Errors
    /// If there is none, or another program has it.
    pub fn port(name: &str) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(format!(r"\\.\Global\{name}"))?;
        Self::new(file.into())
    }

    pub(crate) const fn file(&self) -> &OwnedHandle {
        &self.file
    }

    /// Reads what there is, and waits until there is something.
    ///
    /// # Errors
    /// If the other end is gone.
    pub fn read(&self, bytes: &mut [u8]) -> io::Result<usize> {
        let event = Self::lock(&self.reading);
        let size = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        self.finish(&event, |io| {
            // SAFETY: `finish` keeps `io` and this thread the buffer until
            // the read is over.
            unsafe {
                ReadFile(
                    Handle::raw(&self.file),
                    bytes.as_mut_ptr(),
                    size,
                    ptr::null_mut(),
                    io,
                )
            }
        })
    }

    /// Writes all of `bytes`, which no other thread's bytes come between.
    ///
    /// # Errors
    /// If the other end is gone.
    pub fn write_all(&self, mut bytes: &[u8]) -> io::Result<()> {
        let event = Self::lock(&self.writing);
        while !bytes.is_empty() {
            let size = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            let written = self.finish(&event, |io| {
                // SAFETY: as for reading.
                unsafe {
                    WriteFile(
                        Handle::raw(&self.file),
                        bytes.as_ptr(),
                        size,
                        ptr::null_mut(),
                        io,
                    )
                }
            })?;
            if written == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            bytes = &bytes[written..];
        }
        Ok(())
    }

    /// Ends the reads and writes that are waiting.
    pub fn cancel(&self) {
        // SAFETY: the file is open, and all its reads and writes are ours.
        unsafe { CancelIoEx(Handle::raw(&self.file), ptr::null()) };
    }

    /// A thread that panicked while it held an event left it as it was.
    fn lock(event: &Mutex<OwnedHandle>) -> std::sync::MutexGuard<'_, OwnedHandle> {
        event
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Starts something and waits until it is over.
    pub(crate) fn finish(
        &self,
        event: &OwnedHandle,
        start: impl FnOnce(*mut OVERLAPPED) -> i32,
    ) -> io::Result<usize> {
        let mut io = OVERLAPPED {
            hEvent: Handle::raw(event),
            ..OVERLAPPED::default()
        };
        // SAFETY: only this thread's last error is read.
        if start(&raw mut io) == 0 && unsafe { GetLastError() } != ERROR_IO_PENDING {
            return Err(io::Error::last_os_error());
        }
        let mut size = 0;
        // SAFETY: waits until Windows no longer needs `io` or the buffer.
        Handle::check(unsafe {
            GetOverlappedResult(Handle::raw(&self.file), &raw const io, &raw mut size, 1)
        })?;
        Ok(size as usize)
    }
}
