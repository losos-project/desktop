use std::ffi::c_void;
use std::io;
use std::ptr;

use windows_sys::Win32::System::Environment::SetEnvironmentVariableW;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW, SetDllDirectoryW,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

use crate::handle::Handle;

/// The folder with the Direct3D, OpenGL and Vulkan that draw with the PC's
/// card. In 32-bit programs Windows reads the same name as `SysWOW64`'s.
#[derive(Clone, Debug)]
pub struct Libraries(String);

/// Direct3D 11's own function. What it would make is not asked for.
type CreateDevice = unsafe extern "system" fn(
    adapter: *mut c_void,
    kind: i32,
    software: *mut c_void,
    flags: u32,
    levels: *const i32,
    count: u32,
    version: u32,
    device: *mut *mut c_void,
    level: *mut i32,
    context: *mut *mut c_void,
) -> i32;

/// What Direct3D 11's headers name.
#[repr(u32)]
enum Direct3d {
    /// `D3D_DRIVER_TYPE_HARDWARE`.
    Card = 1,
    /// `D3D11_SDK_VERSION`.
    Version = 7,
}

impl Libraries {
    /// # Errors
    /// If Windows does not say where it is.
    pub fn new() -> io::Result<Self> {
        let mut path = [0; 260];
        let room = u32::try_from(path.len()).map_err(io::Error::other)?;
        // SAFETY: the buffer is ours and as long as it is said to be.
        let length = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), room) } as usize;
        let path = path.get(..length).ok_or(io::ErrorKind::InvalidInput)?;
        Ok(Self(format!(
            r"{}\losos-card",
            String::from_utf16_lossy(path)
        )))
    }

    /// This process, and all that it starts, look here for a library before
    /// they look in Windows' own folder.
    ///
    /// # Errors
    /// If Windows cannot.
    pub fn prefer(&self) -> io::Result<()> {
        for (name, value) in [
            // They would write their logs beside the programs.
            ("DXVK_LOG_LEVEL", "none"),
            ("VKD3D_DEBUG", "none"),
            ("VKD3D_SHADER_DEBUG", "none"),
            // As would Direct3D 12 with what it compiled.
            ("VKD3D_SHADER_CACHE_PATH", "0"),
        ] {
            let (name, value) = (Handle::name(name), Handle::name(value));
            // SAFETY: both texts end with a zero and are copied.
            Handle::check(unsafe { SetEnvironmentVariableW(name.as_ptr(), value.as_ptr()) })?;
        }
        let folder = Handle::name(&self.0);
        // SAFETY: as above.
        Handle::check(unsafe { SetDllDirectoryW(folder.as_ptr()) })
    }

    /// Libraries come from where Windows has them again.
    pub fn leave() {
        // SAFETY: nothing goes in.
        unsafe { SetDllDirectoryW(ptr::null()) };
    }

    /// Whether Direct3D from here finds a card that it can draw with, after
    /// [`Self::prefer`]. It does not where the person keeps Windows' apps off
    /// the card, or where the card cannot do what Direct3D needs.
    #[must_use]
    pub fn draw(&self) -> bool {
        let file = Handle::name(&format!(r"{}\d3d11.dll", self.0));
        // SAFETY: the library is this repository's own, and stays loaded. The
        // function is the one that the type describes; the nulls are what it
        // takes for "any" and "not wanted".
        unsafe {
            let library = LoadLibraryExW(
                file.as_ptr(),
                ptr::null_mut(),
                LOAD_WITH_ALTERED_SEARCH_PATH,
            );
            if library.is_null() {
                return false;
            }
            let Some(create) = GetProcAddress(library, c"D3D11CreateDevice".as_ptr().cast()) else {
                return false;
            };
            let create: CreateDevice = std::mem::transmute(create);
            create(
                ptr::null_mut(),
                Direct3d::Card as i32,
                ptr::null_mut(),
                0,
                ptr::null(),
                0,
                Direct3d::Version as u32,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            ) >= 0
        }
    }
}
