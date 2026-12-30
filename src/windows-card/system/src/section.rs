use std::io;
use std::os::windows::io::OwnedHandle;
use std::ptr;

use windows_card_protocol::{Cookie, Page};
use windows_sys::Win32::Foundation::{DuplicateHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, SEC_COMMIT, SEC_LARGE_PAGES, UnmapViewOfFile,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::handle::Handle;
use crate::program::Program;

/// Memory in large pages, which stays where it is until all who have it let
/// go of it.
#[derive(Debug)]
pub struct Section {
    memory: OwnedHandle,
    size: u64,
}

impl Section {
    /// At least `size` bytes, all zero.
    ///
    /// # Errors
    /// If Windows has not as many large pages.
    pub fn new(size: u64) -> io::Result<Self> {
        let size = size.next_multiple_of(Page::Large.bytes());
        let high = u32::try_from(size >> 32).map_err(io::Error::other)?;
        let low = u32::try_from(size & u64::from(u32::MAX)).map_err(io::Error::other)?;
        // SAFETY: memory without a file or a name, made for us.
        let memory = unsafe {
            Handle::own(CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_READWRITE | SEC_COMMIT | SEC_LARGE_PAGES,
                high,
                low,
                ptr::null(),
            ))
        }?;
        Ok(Self { memory, size })
    }

    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    #[must_use]
    pub const fn pages(&self) -> u64 {
        self.size / Page::Large.bytes()
    }

    /// Writes one of `cookies` at the start of every page, in their order.
    ///
    /// # Errors
    /// If this process has no room to look at the memory.
    pub fn mark(&self, cookies: &[Cookie]) -> io::Result<()> {
        // SAFETY: the whole of the memory, which is ours.
        let view = unsafe {
            MapViewOfFile(
                Handle::raw(&self.memory),
                FILE_MAP_READ | FILE_MAP_WRITE,
                0,
                0,
                0,
            )
        };
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        let view = View(view);
        for (page, cookie) in (0..self.pages()).zip(cookies) {
            let offset = usize::try_from(page * Page::Large.bytes()).map_err(io::Error::other)?;
            // SAFETY: the page is in the view, and nobody else has it yet.
            unsafe {
                let start = view.0.Value.cast::<Cookie>().byte_add(offset);
                start.write_volatile(*cookie);
            }
        }
        Ok(())
    }

    /// A handle to the memory that is good in `program`.
    ///
    /// # Errors
    /// If the program ended.
    pub fn share(&self, program: &Program) -> io::Result<u64> {
        let mut theirs = ptr::null_mut();
        // SAFETY: both processes and the memory are open. The program closes
        // the handle, or Windows does when it ends.
        Handle::check(unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                Handle::raw(&self.memory),
                Handle::raw(program.handle()),
                &raw mut theirs,
                FILE_MAP_READ | FILE_MAP_WRITE,
                0,
                0,
            )
        })?;
        Ok(theirs.addr() as u64)
    }

    /// How much memory Windows has left for everything.
    ///
    /// # Errors
    /// If Windows does not say.
    pub fn left() -> io::Result<u64> {
        let mut status = MEMORYSTATUSEX {
            dwLength: u32::try_from(size_of::<MEMORYSTATUSEX>()).map_err(io::Error::other)?,
            ..MEMORYSTATUSEX::default()
        };
        // SAFETY: the structure is ours and says how long it is.
        Handle::check(unsafe { GlobalMemoryStatusEx(&raw mut status) })?;
        Ok(status.ullAvailPhys)
    }
}

/// Where this process sees the memory.
struct View(MEMORY_MAPPED_VIEW_ADDRESS);

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: it was mapped above, and nothing points into it any more.
        unsafe { UnmapViewOfFile(self.0) };
    }
}
