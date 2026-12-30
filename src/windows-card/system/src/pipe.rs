use std::io;
use std::os::windows::io::OwnedHandle;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, HLOCAL, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES,
};

use crate::handle::Handle;
use crate::program::Program;
use crate::stream::Stream;

/// One program's way to this server.
#[derive(Debug)]
pub struct Pipe(Stream);

impl Pipe {
    /// Who may open the pipe: SYSTEM and administrators in full; everyone,
    /// apps from the Store and sandboxed programs, to read and write, but
    /// not to make a pipe of this name themselves (`0x4`).
    const fn who() -> &'static str {
        "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x12019b;;;WD)(A;;0x12019b;;;AC)\
         S:(ML;;NW;;;LW)"
    }

    /// Makes the next end that a program can come to. With `first`, no other
    /// program may have made a pipe of this name.
    ///
    /// # Errors
    /// If one has, or Windows cannot.
    pub fn new(name: &str, first: bool) -> io::Result<Self> {
        let rules = Rules::new(Self::who())?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).map_err(io::Error::other)?,
            lpSecurityDescriptor: rules.0,
            bInheritHandle: 0,
        };
        let first = if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
        let name = Handle::name(&format!(r"\\.\pipe\{name}"));
        // SAFETY: the name and the rules outlive the call, and the handle is
        // made for us.
        let file = unsafe {
            Handle::own(CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first,
                PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                1 << 16,
                1 << 16,
                0,
                &raw const attributes,
            ))
        }?;
        Stream::new(file).map(Self)
    }

    /// Waits until a program comes.
    ///
    /// # Errors
    /// If it is gone again already.
    pub fn wait(&self) -> io::Result<()> {
        let event: OwnedHandle = Handle::event()?;
        let came = self.0.finish(&event, |io| {
            // SAFETY: `finish` keeps `io` until this is over.
            unsafe { ConnectNamedPipe(Handle::raw(self.0.file()), io) }
        });
        match came {
            // One that came before the call is what we wait for, too.
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_CONNECTED.cast_signed()) => {
                Ok(())
            }
            other => other.map(drop),
        }
    }

    /// The program at the other end.
    ///
    /// # Errors
    /// If it ended already.
    pub fn program(&self) -> io::Result<Program> {
        let mut number = 0;
        // SAFETY: the pipe is open and the number is ours.
        Handle::check(unsafe {
            GetNamedPipeClientProcessId(Handle::raw(self.0.file()), &raw mut number)
        })?;
        Program::numbered(number)
    }

    pub const fn stream(&self) -> &Stream {
        &self.0
    }

    /// Sends the program away. Its driver reports a lost device.
    pub fn close(&self) {
        // SAFETY: the pipe is open and ours.
        unsafe { DisconnectNamedPipe(Handle::raw(self.0.file())) };
        self.0.cancel();
    }
}

/// Rules about who may do what, in memory that Windows made.
struct Rules(PSECURITY_DESCRIPTOR);

impl Rules {
    fn new(text: &str) -> io::Result<Self> {
        let text = Handle::name(text);
        let mut rules = ptr::null_mut();
        // SAFETY: the text ends with a zero, and `rules` is ours.
        Handle::check(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &raw mut rules,
                ptr::null_mut(),
            )
        })?;
        Ok(Self(rules))
    }
}

impl Drop for Rules {
    fn drop(&mut self) {
        // SAFETY: Windows made it with LocalAlloc, for us.
        unsafe { LocalFree(self.0 as HLOCAL) };
    }
}
