//! The program on Windows: the disk and the machine that both the install and
//! `--uninstall` start from.
use std::path::PathBuf;

use losos_windows_installer::release::Arch;
use losos_windows_installer::windows::{self as win, BitLocker, Disk, Layout};
use miette::{Result, bail, miette};
use windows_sys::Win32::System::Ioctl::PARTITION_INFORMATION_EX;

use crate::options::{Options, Task};

mod install;
mod size;
mod uninstall;

use install::install;
use uninstall::uninstall;

/// How many Windows starts `BitLocker` stays suspended for (`suspend_bitlocker`).
const BITLOCKER_REBOOTS: u32 = 2;

fn cache() -> PathBuf {
    let data = std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into());
    PathBuf::from(data).join("LosOS").join("Downloads")
}

/// C:, the disk it is on, that disk's partition table, and C:'s entry in
/// the table.
fn system_disk() -> Result<(String, Disk, Layout, PARTITION_INFORMATION_EX)> {
    let drive = win::system_drive();
    let extent = win::volume_extent(&drive)?;
    let disk = Disk::open(extent.DiskNumber)?;
    let table = disk.read_layout()?;
    let windows = *table
        .at(extent.StartingOffset.cast_unsigned())
        .ok_or_else(|| miette!("{drive} is not a partition of disk {}", disk.number))?;
    Ok((drive, disk, table, windows))
}

pub fn run(o: &Options) -> Result<()> {
    if !win::ensure_admin()? {
        return Ok(());
    }
    match o.task {
        Task::Install => install(o),
        Task::Uninstall => uninstall(o),
    }
}

fn check(m: &win::Machine, arch: &Arch) -> Result<()> {
    if !m.uefi {
        bail!(
            help = "Switch the firmware from legacy/CSM to UEFI boot, which needs Windows on a GPT disk.",
            "Windows started in legacy BIOS mode; LosOS boots only with UEFI"
        );
    }
    if m.arch() != Some(arch.name) {
        bail!(
            "this installer is for {} machines, and this one is {}",
            arch.name,
            m.arch().unwrap_or("another architecture")
        );
    }
    if m.secure_boot {
        bail!(
            help = "Turn Secure Boot off in the firmware settings (and, with BitLocker on, have the \
                    recovery key at hand when Windows next starts), then run this again.",
            "Secure Boot is on, and LosOS's boot loader and kernel are not signed yet (docs/not-done.md)"
        );
    }
    if m.bitlocker == BitLocker::Converting {
        bail!(
            "BitLocker is still encrypting or decrypting the drive; run this again once it is done"
        );
    }
    Ok(())
}
