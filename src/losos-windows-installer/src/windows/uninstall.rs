//! Taking LosOS off the disk again: its partitions, what it put on the
//! ESP, and its boot entry.
use std::fs;

use miette::Result;

use super::disk::Disk;
use super::esp::MountedEsp;
use super::firmware::{boot_entries, enable_firmware_access, is_ours, set_variable};
use super::layout::Layout;
use crate::efi;
use crate::guid::{Guid, types};

/// LosOS's partitions on `layout`: the run of partitions of LosOS's types
/// directly behind Windows' at `windows_end`. Only that run, so another
/// Linux elsewhere on the disk is left alone.
#[must_use]
pub fn losos_partitions(layout: &Layout, windows_end: u64, usr: &[Guid]) -> Vec<usize> {
    let ours =
        |g: Guid| g == types::XBOOTLDR || g == types::HOME || g == types::SWAP || usr.contains(&g);
    let mut sorted: Vec<usize> = (0..layout.entries.len()).collect();
    sorted.sort_by_key(|&i| layout.entries[i].StartingOffset);
    sorted
        .into_iter()
        .skip_while(|&i| layout.entries[i].StartingOffset.cast_unsigned() < windows_end)
        .take_while(|&i| ours(Layout::type_of(&layout.entries[i])))
        .collect()
}

/// Takes the partitions `which` counts off the disk.
///
/// # Errors
/// When Windows does not take the new table.
pub fn remove_partitions(disk: &Disk, layout: &Layout, which: &[usize]) -> Result<()> {
    let mut after = layout.clone();
    let mut keep = Vec::new();
    for (i, e) in layout.entries.iter().enumerate() {
        if !which.contains(&i) {
            keep.push(*e);
        }
    }
    after.entries = keep;
    disk.write_layout(&after)
}

/// Whether `path`, from the marker, names something inside the ESP: plain
/// names, joined by `/` or `\\`, and nothing that Windows reads as more
/// (a drive, a stream, `..`).
#[must_use]
pub fn is_below_esp(path: &str) -> bool {
    !path.trim().is_empty()
        && path.split(['/', '\\']).all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.contains([':', '*', '?', '"', '<', '>', '|'])
        })
}

/// Whether this installer left its marker on the ESP of `disk`. Without it no
/// partition is deleted.
///
/// # Errors
/// When the ESP cannot be mounted.
pub fn has_install_marker(disk: u32, esp_offset: u64) -> Result<bool> {
    let esp = MountedEsp::mount(disk, esp_offset)?;
    Ok(esp
        .root
        .join(crate::install::MARKER.replace('/', "\\"))
        .is_file())
}

/// Removes what the marker lists from the ESP and returns what went.
///
/// # Errors
/// When the ESP cannot be mounted.
pub fn remove_esp_files(disk: u32, esp_offset: u64) -> Result<Vec<String>> {
    let esp = MountedEsp::mount(disk, esp_offset)?;
    let marker = esp.root.join(crate::install::MARKER.replace('/', "\\"));
    let Ok(list) = fs::read_to_string(&marker) else {
        return Ok(Vec::new());
    };
    let mut removed = Vec::new();
    for path in list.lines().filter(|l| !l.trim().is_empty()) {
        // The marker is on a disk anything can write: what it lists is
        // only ever below the ESP, never a drive, a root or a `..`.
        if !is_below_esp(path) {
            continue;
        }
        let full = esp.root.join(path.replace('/', "\\"));
        if fs::remove_file(&full).is_ok() {
            removed.push(path.to_owned());
        }
        // The directories it leaves empty go too; a full one stays.
        let mut dir = full.parent();
        while let Some(d) = dir {
            if d == esp.root || fs::remove_dir(d).is_err() {
                break;
            }
            dir = d.parent();
        }
    }
    Ok(removed)
}

/// Removes LosOS's boot entry. False when there was none.
///
/// # Errors
/// When the firmware cannot be read or does not take the change.
pub fn remove_boot_entry(loader: &str) -> Result<bool> {
    enable_firmware_access()?;
    let (order, entries) = boot_entries()?;
    let Some((number, _)) = entries.iter().find(|(_, d)| is_ours(d, loader)) else {
        return Ok(false);
    };
    let order: Vec<u16> = order.into_iter().filter(|n| n != number).collect();
    set_variable("BootOrder", &efi::encode_order(&order))?;
    set_variable(&efi::boot_variable(*number), &[])?;
    Ok(true)
}
