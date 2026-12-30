//! A drive letter's volume: how far it can shrink, its new size, its free
//! space, and the disk it is on.
use std::path::Path;

use losos_windows_calls::{Extent, Volume};
use miette::{IntoDiagnostic, Result, WrapErr, bail, miette};

use super::powershell::powershell;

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
    Volume::free_space(path).into_diagnostic()
}

/// Which disk a drive letter's volume is on, and where.
///
/// # Errors
/// When Windows does not say, or the volume spans several disks.
pub fn volume_extent(drive: &str) -> Result<Extent> {
    let extents = Volume::open(drive)
        .into_diagnostic()
        .wrap_err_with(|| format!("opening {drive}"))?
        .extents()
        .into_diagnostic()
        .wrap_err_with(|| format!("finding {drive}'s disk"))?;
    if extents.count() != 1 {
        bail!(
            "{drive} spans {} disks (a dynamic or Storage Spaces volume), which LosOS cannot share",
            extents.count()
        );
    }
    Ok(extents.first())
}
