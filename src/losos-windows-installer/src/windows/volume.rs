//! A drive letter's volume: how far it can shrink, its new size, its free
//! space, and the disk it is on.
use std::fs::OpenOptions;
use std::mem::size_of;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use miette::{IntoDiagnostic, Result, WrapErr, bail, miette};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
};
use windows_sys::Win32::System::Ioctl::{DISK_EXTENT, VOLUME_DISK_EXTENTS};

use super::ioctl::{buffer, bytes_of, ioctl};
use super::powershell::powershell;
use super::{last_error, wide};

fn letter(drive: &str) -> char {
    drive.chars().next().unwrap_or('C')
}

/// How far C: can be shrunk, as Disk Management's "Shrink Volume" computes
/// it: (smallest size, current maximum).
///
/// # Errors
/// When `PowerShell` fails or gives no sizes.
pub fn supported_size(drive: &str) -> Result<(u64, u64)> {
    let v = powershell(&format!(
        "Get-PartitionSupportedSize -DriveLetter {} | Select-Object SizeMin, SizeMax",
        letter(drive)
    ))?;
    let field = |name: &str| {
        v[name]
            .as_u64()
            .ok_or_else(|| miette!("Get-PartitionSupportedSize gave no {name}"))
    };
    Ok((field("SizeMin")?, field("SizeMax")?))
}

/// Makes the partition of `drive` `size` bytes long.
///
/// # Errors
/// When Windows does not resize it.
pub fn resize(drive: &str, size: u64) -> Result<()> {
    powershell(&format!(
        "Resize-Partition -DriveLetter {} -Size {size}",
        letter(drive)
    ))
    .wrap_err_with(|| format!("resizing {drive}"))?;
    Ok(())
}

/// Free space on the drive holding `path`.
///
/// # Errors
/// When Windows does not say.
pub fn free_space(path: &Path) -> Result<u64> {
    let path = wide(path);
    let mut free = 0u64;
    // SAFETY: free is valid for the call; the other outputs may be null.
    if unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &raw mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(last_error()).into_diagnostic();
    }
    Ok(free)
}

/// Which disk a drive letter's volume is on, and where.
///
/// # Errors
/// When Windows does not say, or the volume spans several disks.
pub fn volume_extent(drive: &str) -> Result<DISK_EXTENT> {
    let file = OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(format!(r"\\.\{drive}"))
        .into_diagnostic()
        .wrap_err_with(|| format!("opening {drive}"))?;
    let mut out = buffer(size_of::<VOLUME_DISK_EXTENTS>() + 8 * size_of::<DISK_EXTENT>());
    ioctl(
        file.as_raw_handle() as HANDLE,
        IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
        &[],
        bytes_of(&mut out),
    )
    .into_diagnostic()
    .wrap_err_with(|| format!("finding {drive}'s disk"))?;
    // SAFETY: the call filled a VOLUME_DISK_EXTENTS at the buffer's start.
    let extents = unsafe { &*out.as_ptr().cast::<VOLUME_DISK_EXTENTS>() };
    if extents.NumberOfDiskExtents != 1 {
        bail!(
            "{drive} spans {} disks (a dynamic or Storage Spaces volume), which LosOS cannot share",
            extents.NumberOfDiskExtents
        );
    }
    Ok(extents.Extents[0])
}
