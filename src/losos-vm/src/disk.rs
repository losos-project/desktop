//! Disks of the computer's plugged into a running machine's USB controller.

use std::{
    fs::OpenOptions,
    io,
    os::{
        fd::{AsFd, BorrowedFd},
        unix::fs::OpenOptionsExt,
    },
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{Error, Monitor, Result};

/// A disk of the computer's, or a partition of one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Disk {
    device: PathBuf,
    serial: String,
    read_only: bool,
    sectors: (u32, u32),
}

impl Disk {
    /// The block device `device`, which the machine knows by `serial`, of 20
    /// characters at most.
    #[must_use]
    pub fn new(device: &Path, serial: &str) -> Disk {
        Disk {
            device: device.to_owned(),
            serial: serial.to_owned(),
            read_only: false,
            sectors: (512, 512),
        }
    }

    /// The same, for the machine to only read when `read_only`.
    #[must_use]
    pub fn read_only(self, read_only: bool) -> Disk {
        Disk { read_only, ..self }
    }

    /// The same, with sectors that are `sectors` bytes large: those it is
    /// spoken to in, and those it has.
    #[must_use]
    pub fn sectors(self, sectors: (u32, u32)) -> Disk {
        Disk { sectors, ..self }
    }

    /// What it is called in the machine's QEMU, by its device's name: there
    /// is one of each.
    fn id(&self) -> Result<String> {
        let name = self.device.file_name().and_then(|name| name.to_str());
        let plain =
            |name: &&str| name.len() < 25 && name.bytes().all(|b| b.is_ascii_alphanumeric());
        name.filter(plain)
            .map(|name| format!("disk-{name}"))
            .ok_or_else(|| Error::Name(self.device.display().to_string()))
    }
}

impl Monitor {
    /// Plugs `disk` in: opened here, so that QEMU's user needs no right to it.
    ///
    /// # Errors
    /// It cannot be opened, or QEMU refuses.
    pub fn plug_disk(&mut self, disk: &Disk) -> Result<()> {
        let id = disk.id()?;
        // As QEMU will use it: it takes no file that was opened another way.
        let direct = rustix::fs::OFlags::DIRECT.bits().cast_signed();
        let file = OpenOptions::new()
            .read(true)
            .write(!disk.read_only)
            .custom_flags(direct)
            .open(&disk.device)?;
        let set = self.hand(file.as_fd())?;
        let (logical, physical) = disk.sectors;
        let plugged = self.attach(
            &json!({
                "driver": "raw", "node-name": id, "read-only": disk.read_only,
                "discard": "unmap", "cache": { "direct": true },
                "file": {
                    "driver": "host_device", "filename": format!("/dev/fdset/{set}"),
                    "read-only": disk.read_only, "discard": "unmap",
                    "cache": { "direct": true },
                },
            }),
            &json!({
                "driver": "usb-storage", "id": id, "bus": "usb.0", "drive": id,
                "serial": disk.serial,
                "logical_block_size": logical, "physical_block_size": physical,
            }),
        );
        // QEMU has its own copy by now, or has no use for this one.
        self.run("remove-fd", &json!({ "fdset-id": set }))?;
        plugged
    }

    /// Hands QEMU `file`, and gives the number of the set it is in there.
    pub(crate) fn hand(&mut self, file: BorrowedFd) -> Result<u64> {
        let handed = self.run_with("add-fd", &json!({}), file)?;
        let set = handed["fdset-id"].as_u64();
        Ok(set.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?)
    }

    /// Plugs in `device`, which has what `node` describes.
    pub(crate) fn attach(&mut self, node: &Value, device: &Value) -> Result<()> {
        self.run("blockdev-add", node)?;
        let plugged = self.run("device_add", device);
        if let (Err(_), Some(id)) = (&plugged, node["node-name"].as_str()) {
            self.forget(id)?;
        }
        plugged.map(drop)
    }

    /// Unplugs it again. What the machine wrote is on it after this. One that
    /// is gone already is no failure.
    ///
    /// # Errors
    /// QEMU refuses for another reason, or the machine does not let it go.
    pub fn unplug_disk(&mut self, disk: &Disk) -> Result<()> {
        let id = disk.id()?;
        self.pull(&id)
    }

    /// Unplugs the device `id` and has QEMU close what it had.
    pub(crate) fn pull(&mut self, id: &str) -> Result<()> {
        self.unplug(id)?;
        self.forget(id)
    }

    /// Has QEMU close what a disk was, once its device has let go of it.
    fn forget(&mut self, id: &str) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            match self.run("blockdev-del", &json!({ "node-name": id })) {
                Err(Error::Refused { description, .. })
                    if description.contains("in use") && Instant::now() < end =>
                {
                    thread::sleep(Duration::from_millis(100));
                }
                Err(Error::Refused { description, .. })
                    if description.contains("Failed to find node") =>
                {
                    return Ok(());
                }
                answer => return answer.map(drop),
            }
        }
    }
}
