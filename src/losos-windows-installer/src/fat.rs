//! The XBOOTLDR partition's FAT filesystem, made without Windows.
//!
//! Windows would format it if asked, but only as a volume it has mounted,
//! and it mounts nothing from a partition of XBOOTLDR's type. So the
//! filesystem is written straight into the new partition, which Windows has
//! not mounted and never will, the same way the `/usr` halves are.
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use fatfs::{FatType, FileSystem, FormatVolumeOptions, FsOptions};
use miette::{IntoDiagnostic, Result, WrapErr};

use crate::disk::{Device, Window};
use crate::install::EspFile;

/// Formats `len` bytes at `start` as FAT32 and copies `files` (path on the
/// new filesystem, local file) onto it.
///
/// # Errors
/// When a file cannot be read, or the disk fails or is full.
pub fn format(
    device: &mut Device,
    start: u64,
    len: u64,
    label: [u8; 11],
    files: &[(&str, &Path)],
) -> Result<()> {
    // The filesystem's sector is the disk's: Linux refuses to mount a FAT
    // whose sectors are smaller than the device's, which a 4Kn disk's are not.
    let sector = u16::try_from(device.sector_size()).into_diagnostic()?;
    {
        let window = Window::new(device, start, len);
        fatfs::format_volume(
            window,
            FormatVolumeOptions::new()
                .fat_type(FatType::Fat32)
                .bytes_per_sector(sector)
                .bytes_per_cluster(4096.max(u32::from(sector)))
                .volume_label(label),
        )
        .into_diagnostic()
        .wrap_err("formatting the boot partition")?;
    }
    let fs = FileSystem::new(Window::new(device, start, len), FsOptions::new())
        .into_diagnostic()
        .wrap_err("opening the boot partition")?;
    for (target, source) in files {
        let mut input = fs::File::open(source)
            .into_diagnostic()
            .wrap_err_with(|| source.display().to_string())?;
        let mut output = create(&fs, target)?;
        io::copy(&mut input, &mut output)
            .into_diagnostic()
            .wrap_err_with(|| format!("copying {} to the boot partition", source.display()))?;
        output.flush().into_diagnostic()?;
    }
    fs.unmount().into_diagnostic()?;
    Ok(())
}

/// Writes `files` onto the FAT filesystem at `start`, making their directories,
/// and returns the paths that were not there before.
///
/// # Errors
/// When there is no FAT filesystem, or the disk fails or is full.
pub fn put(device: &mut Device, start: u64, len: u64, files: &[EspFile]) -> Result<Vec<String>> {
    // What `mountvol` and a copy do on Windows; this is a disk image's way of
    // doing the same.
    let fs = FileSystem::new(Window::new(device, start, len), FsOptions::new())
        .into_diagnostic()
        .wrap_err("opening the ESP")?;
    let mut created = Vec::new();
    for file in files {
        let existed = fs.root_dir().open_file(&file.path).is_ok();
        if existed && !file.replace {
            continue;
        }
        let mut output = create(&fs, &file.path)?;
        output.truncate().into_diagnostic()?;
        output.write_all(file.bytes).into_diagnostic()?;
        output.flush().into_diagnostic()?;
        if !existed {
            created.push(file.path.clone());
        }
    }
    fs.unmount().into_diagnostic()?;
    Ok(created)
}

/// Removes `paths` from the FAT filesystem at `start`, and the directories
/// that leaves empty.
///
/// # Errors
/// When there is no FAT filesystem. A path already gone is not an error.
pub fn remove(device: &mut Device, start: u64, len: u64, paths: &[String]) -> Result<()> {
    let fs = FileSystem::new(Window::new(device, start, len), FsOptions::new())
        .into_diagnostic()
        .wrap_err("opening the ESP")?;
    for path in paths {
        let _ = fs.root_dir().remove(path);
        let mut parent = path.as_str();
        while let Some((dir, _)) = parent.rsplit_once('/') {
            // FAT refuses to remove a directory that still holds anything.
            if fs.root_dir().remove(dir).is_err() {
                break;
            }
            parent = dir;
        }
    }
    fs.unmount().into_diagnostic()?;
    Ok(())
}

/// Opens `path` for writing, creating it and every directory above it.
fn create<'a, T: fatfs::ReadWriteSeek>(
    fs: &'a FileSystem<T>,
    path: &str,
) -> Result<fatfs::File<'a, T>> {
    let mut dir = fs.root_dir();
    let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let name = parts.pop().unwrap_or_default();
    for part in parts {
        dir = match dir.open_dir(part) {
            Ok(d) => d,
            Err(_) => dir
                .create_dir(part)
                .into_diagnostic()
                .wrap_err_with(|| format!("making {part}"))?,
        };
    }
    dir.create_file(name)
        .into_diagnostic()
        .wrap_err_with(|| format!("creating {path}"))
}
