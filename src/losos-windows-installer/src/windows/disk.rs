//! A physical disk: its geometry, and reading and writing its partition
//! table.
use std::fs::{File, OpenOptions};
use std::mem::{offset_of, size_of};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;

use miette::{IntoDiagnostic, Result, WrapErr, bail};
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows_sys::Win32::System::Ioctl::{
    DISK_GEOMETRY_EX, DRIVE_LAYOUT_INFORMATION_EX, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_DISK_GET_DRIVE_LAYOUT_EX, IOCTL_DISK_SET_DRIVE_LAYOUT_EX, IOCTL_DISK_UPDATE_PROPERTIES,
    PARTITION_INFORMATION_EX, PARTITION_STYLE_GPT,
};

use super::ioctl::{buffer, bytes_of, ioctl};
use super::layout::Layout;
use crate::disk::Device;

pub struct Disk {
    pub number: u32,
    file: File,
    pub sector: u64,
    pub size: u64,
}

impl Disk {
    /// Opens `\\.\PhysicalDrive<number>` for reading and writing.
    ///
    /// # Errors
    /// When there is no such disk, or its geometry cannot be read.
    pub fn open(number: u32) -> Result<Disk> {
        let path = format!(r"\\.\PhysicalDrive{number}");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&path)
            .into_diagnostic()
            .wrap_err_with(|| format!("opening {path}"))?;
        let mut out = buffer(size_of::<DISK_GEOMETRY_EX>() + 256);
        ioctl(
            file.as_raw_handle() as HANDLE,
            IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
            &[],
            bytes_of(&mut out),
        )
        .into_diagnostic()
        .wrap_err("reading the disk's geometry")?;
        // SAFETY: the call filled a DISK_GEOMETRY_EX at the buffer's start.
        let geometry = unsafe { &*out.as_ptr().cast::<DISK_GEOMETRY_EX>() };
        Ok(Disk {
            number,
            file,
            sector: u64::from(geometry.Geometry.BytesPerSector),
            size: geometry.DiskSize.cast_unsigned(),
        })
    }

    fn handle(&self) -> HANDLE {
        self.file.as_raw_handle() as HANDLE
    }

    /// The partition table as it is now.
    ///
    /// # Errors
    /// When the table cannot be read or is not GPT.
    pub fn read_layout(&self) -> Result<Layout> {
        let entry = size_of::<PARTITION_INFORMATION_EX>();
        let head = offset_of!(DRIVE_LAYOUT_INFORMATION_EX, PartitionEntry);
        let mut count = 128;
        loop {
            let mut out = buffer(head + count * entry);
            match ioctl(
                self.handle(),
                IOCTL_DISK_GET_DRIVE_LAYOUT_EX,
                &[],
                bytes_of(&mut out),
            ) {
                Ok(_) => {}
                Err(e) if e.raw_os_error() == Some(ERROR_INSUFFICIENT_BUFFER.cast_signed()) => {
                    count *= 2;
                    continue;
                }
                Err(e) => {
                    return Err(e)
                        .into_diagnostic()
                        .wrap_err("reading the partition table");
                }
            }
            // SAFETY: the call wrote a DRIVE_LAYOUT_INFORMATION_EX with
            // PartitionCount entries into the buffer, which is aligned for it.
            let header = unsafe { out.as_ptr().cast::<DRIVE_LAYOUT_INFORMATION_EX>().read() };
            if header.PartitionStyle != PARTITION_STYLE_GPT as u32 {
                bail!(
                    "the disk Windows is on has an MBR partition table; LosOS needs GPT, as UEFI machines use"
                );
            }
            let base = out.as_ptr().cast::<u8>();
            let entries = (0..header.PartitionCount as usize)
                .map(|i| {
                    // SAFETY: entry i lies within the bytes the call wrote.
                    unsafe {
                        base.add(head + i * entry)
                            .cast::<PARTITION_INFORMATION_EX>()
                            .read_unaligned()
                    }
                })
                // Unused GPT slots come back as zero-length entries.
                .filter(|e| e.PartitionLength > 0)
                .collect();
            return Ok(Layout { header, entries });
        }
    }

    /// Replaces the partition table with `layout`.
    ///
    /// # Errors
    /// When Windows does not take the table.
    pub fn write_layout(&self, layout: &Layout) -> Result<()> {
        let entry = size_of::<PARTITION_INFORMATION_EX>();
        let head = offset_of!(DRIVE_LAYOUT_INFORMATION_EX, PartitionEntry);
        let mut header = layout.header;
        header.PartitionCount = u32::try_from(layout.entries.len()).into_diagnostic()?;
        let mut input = buffer(head + layout.entries.len().max(1) * entry);
        let start = input.as_mut_ptr();
        // SAFETY: both writes stay inside the buffer, which is sized for
        // the header and every entry.
        unsafe {
            start.cast::<DRIVE_LAYOUT_INFORMATION_EX>().write(header);
            for (i, e) in layout.entries.iter().enumerate() {
                start
                    .cast::<u8>()
                    .add(head + i * entry)
                    .cast::<PARTITION_INFORMATION_EX>()
                    .write_unaligned(*e);
            }
        }
        let len = head + layout.entries.len() * entry;
        ioctl(
            self.handle(),
            IOCTL_DISK_SET_DRIVE_LAYOUT_EX,
            &bytes_of(&mut input)[..len],
            &mut [],
        )
        .into_diagnostic()
        .wrap_err("writing the partition table")?;
        ioctl(self.handle(), IOCTL_DISK_UPDATE_PROPERTIES, &[], &mut [])
            .into_diagnostic()
            .wrap_err("telling Windows the partition table changed")?;
        Ok(())
    }

    /// The disk to read and write whole sectors of.
    ///
    /// # Errors
    /// When Windows gives no second handle.
    pub fn device(&self) -> Result<Device> {
        Ok(Device::new(
            self.file.try_clone().into_diagnostic()?,
            self.sector,
        ))
    }
}
