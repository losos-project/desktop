//! The running Windows machine as an install target.
//!
//! Everything here asks Windows itself: the partition table through the
//! disk driver's layout calls, C:'s size through the Storage module's
//! `Resize-Partition` (which moves NTFS's own structures out of the way, as
//! Disk Management's "Shrink Volume" does), `BitLocker` through its WMI class,
//! the firmware's boot entries through the UEFI variable calls. PowerShell
//! is used only where Windows offers no call a program can make without
//! COM, and only for numbers, read back as JSON, so nothing depends on the
//! language Windows is set to.
//!
//! None of this has run on a Windows machine yet; docs/windows-installer.md
//! says what has been tested and how.
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;

use windows_sys::core::GUID;

use crate::guid::Guid;

mod bitlocker;
mod disk;
mod esp;
mod firmware;
mod ioctl;
mod layout;
mod machine;
mod powershell;
mod target;
mod uninstall;
mod volume;

pub use bitlocker::{BitLocker, bitlocker, suspend_bitlocker};
pub use disk::Disk;
pub use esp::MountedEsp;
pub use layout::Layout;
pub use machine::{Machine, disable_fast_startup, ensure_admin, machine, system_drive};
pub use target::WindowsTarget;
pub use uninstall::{
    has_install_marker, is_below_esp, losos_partitions, remove_boot_entry, remove_esp_files,
    remove_partitions,
};
pub use volume::{free_space, resize, supported_size, volume_extent};

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

/// The size of a `T`, as the Windows calls take it.
fn size_of_u32<T>() -> u32 {
    u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
}

fn last_error() -> io::Error {
    io::Error::last_os_error()
}

fn to_guid(g: Guid) -> GUID {
    let (data1, data2, data3, data4) = g.as_fields();
    GUID {
        data1,
        data2,
        data3,
        data4: *data4,
    }
}

fn from_guid(g: &GUID) -> Guid {
    Guid::from_fields(g.data1, g.data2, g.data3, &g.data4)
}
