//! What the running machine is.

use std::io;

use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;
use windows_sys::Win32::System::SystemInformation::{
    FIRMWARE_TYPE, FirmwareTypeUefi, GetFirmwareType, GlobalMemoryStatusEx,
    IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};

use crate::call::Call;

/// A kind of processor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Processor {
    /// AMD's and Intel's 64-bit ones.
    X86_64,
    /// Arm's 64-bit ones.
    Aarch64,
    /// Any other, by its `IMAGE_FILE_MACHINE` number.
    Other(u16),
}

/// The machine Windows runs on.
pub struct System;

impl System {
    /// Whether Windows started through UEFI, and not a legacy BIOS.
    #[must_use]
    pub fn is_uefi() -> bool {
        let mut firmware: FIRMWARE_TYPE = 0;
        // SAFETY: firmware is valid for the call.
        unsafe { GetFirmwareType(&raw mut firmware) != 0 && firmware == FirmwareTypeUefi }
    }

    /// The machine's own processor, whichever this program was built for;
    /// `None` when Windows does not say.
    #[must_use]
    pub fn processor() -> Option<Processor> {
        let (mut process, mut native) = (0, 0);
        // SAFETY: both outputs are valid for the call.
        let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &raw mut process, &raw mut native) };
        (ok != 0).then_some(match native {
            IMAGE_FILE_MACHINE_AMD64 => Processor::X86_64,
            IMAGE_FILE_MACHINE_ARM64 => Processor::Aarch64,
            other => Processor::Other(other),
        })
    }

    /// The RAM Windows can use, in bytes.
    ///
    /// # Errors
    /// When Windows does not say.
    pub fn memory() -> io::Result<u64> {
        let mut memory = MEMORYSTATUSEX {
            dwLength: Call::size_of::<MEMORYSTATUSEX>(),
            ..MEMORYSTATUSEX::default()
        };
        // SAFETY: memory is valid for the call and says its own size.
        if unsafe { GlobalMemoryStatusEx(&raw mut memory) } == 0 {
            return Err(Call::error());
        }
        Ok(memory.ullTotalPhys)
    }

    /// The drive letters in use, a bit for each from A on.
    #[must_use]
    pub fn drive_letters() -> u32 {
        // SAFETY: no arguments.
        unsafe { GetLogicalDrives() }
    }
}
