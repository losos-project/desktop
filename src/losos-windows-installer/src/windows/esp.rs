//! Reaching the EFI system partition, which Windows does not mount itself.
use std::path::PathBuf;
use std::process::Command;

use miette::{IntoDiagnostic, Result, bail, miette};
use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;

use super::powershell::system_tool;
use super::volume::volume_extent;

/// The ESP mounted at a free drive letter for as long as this lives, with
/// `mountvol`, which is the one way Windows offers to reach it.
pub struct MountedEsp {
    pub root: PathBuf,
    drive: String,
}

impl MountedEsp {
    /// Mounts the ESP.
    ///
    /// # Errors
    /// When no drive letter is free, `mountvol` fails, or the ESP Windows
    /// booted from is not the one at `esp_offset` on `disk`.
    pub fn mount(disk: u32, esp_offset: u64) -> Result<MountedEsp> {
        // SAFETY: no arguments.
        let used = unsafe { GetLogicalDrives() };
        let free = (b'D'..=b'Z')
            .rev()
            .find(|l| used & (1 << (l - b'A')) == 0)
            .ok_or_else(|| miette!("there is no free drive letter to mount the ESP at"))?;
        let drive = format!("{}:", free as char);
        let status = Command::new(system_tool("mountvol"))
            .args([drive.as_str(), "/S"])
            .status()
            .into_diagnostic()?;
        if !status.success() {
            bail!("mountvol could not mount the EFI system partition ({status})");
        }
        let mounted = MountedEsp {
            root: PathBuf::from(format!("{drive}\\")),
            drive: drive.clone(),
        };
        // mountvol mounts the ESP Windows booted from; it has to be the one
        // on the disk LosOS goes on, since that is where Limine looks for
        // LosOS and for Windows' boot manager.
        let extent = volume_extent(&drive)?;
        if extent.DiskNumber != disk || extent.StartingOffset.cast_unsigned() != esp_offset {
            bail!(
                "Windows boots from an EFI system partition on another disk than the one it is installed on"
            );
        }
        Ok(mounted)
    }
}

impl Drop for MountedEsp {
    fn drop(&mut self) {
        let _ = Command::new(system_tool("mountvol"))
            .args([self.drive.as_str(), "/D"])
            .status();
    }
}
