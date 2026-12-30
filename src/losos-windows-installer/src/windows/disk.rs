//! A physical disk: its geometry, and reading and writing its partition
//! table.
use losos_windows_calls::PhysicalDrive;
use miette::{IntoDiagnostic, Result, WrapErr, bail};

use super::layout::Layout;
use crate::disk::Device;

pub struct Disk {
    pub number: u32,
    drive: PhysicalDrive,
    pub sector: u64,
    pub size: u64,
}

impl Disk {
    /// Opens `\\.\PhysicalDrive<number>` for reading and writing.
    ///
    /// # Errors
    /// When there is no such disk, or its geometry cannot be read.
    pub fn open(number: u32) -> Result<Disk> {
        let drive = PhysicalDrive::open(number)
            .into_diagnostic()
            .wrap_err_with(|| format!(r"opening \\.\PhysicalDrive{number}"))?;
        let geometry = drive
            .geometry()
            .into_diagnostic()
            .wrap_err("reading the disk's geometry")?;
        Ok(Disk {
            number,
            drive,
            sector: geometry.sector(),
            size: geometry.size(),
        })
    }

    /// The partition table as it is now.
    ///
    /// # Errors
    /// When the table cannot be read or is not GPT.
    pub fn read_layout(&self) -> Result<Layout> {
        let table = self
            .drive
            .read_gpt()
            .into_diagnostic()
            .wrap_err("reading the partition table")?;
        let Some((header, entries)) = table else {
            bail!(
                "the disk Windows is on has an MBR partition table; LosOS needs GPT, as UEFI machines use"
            );
        };
        Ok(Layout { header, entries })
    }

    /// Replaces the partition table with `layout`.
    ///
    /// # Errors
    /// When Windows does not take the table.
    pub fn write_layout(&self, layout: &Layout) -> Result<()> {
        self.drive
            .write_gpt(&layout.header, &layout.entries)
            .into_diagnostic()
            .wrap_err("writing the partition table")?;
        self.drive
            .update_properties()
            .into_diagnostic()
            .wrap_err("telling Windows the partition table changed")
    }

    /// The disk to read and write whole sectors of.
    ///
    /// # Errors
    /// When Windows gives no second handle.
    pub fn device(&self) -> Result<Device> {
        Ok(Device::new(
            self.drive.file().into_diagnostic()?,
            self.sector,
        ))
    }
}
