//! PCI devices of the computer's, handed to a machine through VFIO.

use std::{
    fs,
    os::unix::fs::chown,
    path::{Path, PathBuf},
};

use crate::{Error, Result, host::Tool};

/// A PCI device of the computer's, by its address.
pub struct PciDevice<'a> {
    address: &'a str,
}

impl<'a> PciDevice<'a> {
    /// The devices that no machine ever gets, such as what the computer's own
    /// disk is on (losos-peripherals-keep.service).
    const fn kept() -> &'static str {
        "/run/losos-passthrough/keep"
    }

    /// The device at `address`.
    #[must_use]
    pub fn at(address: &'a str) -> PciDevice<'a> {
        PciDevice { address }
    }

    fn folder(&self) -> PathBuf {
        Path::new("/sys/bus/pci/devices").join(self.address)
    }

    fn driver(&self) -> Option<String> {
        let driver = fs::read_link(self.folder().join("driver")).ok()?;
        Some(driver.file_name()?.to_str()?.to_owned())
    }

    /// Where it is noted that a machine's start took this one, which goes back
    /// when the machine ends. One that VFIO had before stays with it.
    fn note(&self) -> PathBuf {
        Path::new("/run/losos-machine-keeper/taken").join(self.address)
    }

    /// Takes the device from the computer, and gives its file to `user`.
    ///
    /// # Errors
    /// The computer needs it, has none, or cannot fence it.
    pub fn take(&self, user: u32) -> Result<()> {
        let address = self.address;
        let kept = fs::read_to_string(PciDevice::kept()).unwrap_or_default();
        if kept.lines().any(|line| line == address) {
            return Err(Error::Conflict(format!(
                "the PC itself needs the device {address}"
            )));
        }
        if !self.folder().exists() {
            return Err(Error::Conflict(format!("there is no device {address}")));
        }
        let group = fs::read_link(self.folder().join("iommu_group")).map_err(|_| {
            Error::Conflict(format!("the PC has no IOMMU to fence the device {address}"))
        })?;
        if self.driver().as_deref() != Some("vfio-pci") {
            let note = self.note();
            if let Some(folder) = note.parent() {
                fs::create_dir_all(folder).map_err(Error::file(folder.display()))?;
            }
            fs::write(&note, "").map_err(Error::file(note.display()))?;
            Tool::run("modprobe", &["vfio-pci"])?;
            self.hand("vfio-pci")?;
        }
        let file = Path::new("/dev/vfio").join(group.file_name().unwrap_or_default());
        chown(&file, Some(user), None).map_err(Error::file(file.display()))
    }

    /// Gives it back to the computer's own driver, if it was taken from it.
    pub fn give_back(&self) {
        if let Ok(group) = fs::read_link(self.folder().join("iommu_group")) {
            let file = Path::new("/dev/vfio").join(group.file_name().unwrap_or_default());
            let _ = chown(file, Some(0), None);
        }
        if fs::remove_file(self.note()).is_ok()
            && let Err(error) = self.hand("")
        {
            tracing::warn!("{} does not come back: {error}", self.address);
        }
    }

    /// Has the driver `wanted` drive it, or whichever the computer has.
    fn hand(&self, wanted: &str) -> Result<()> {
        let folder = self.folder();
        let write =
            |file: PathBuf, text: &str| fs::write(&file, text).map_err(Error::file(file.display()));
        write(folder.join("driver_override"), &format!("{wanted}\n"))?;
        if self.driver().is_some_and(|driver| driver != wanted) {
            write(folder.join("driver/unbind"), self.address)?;
        }
        if self.driver().is_none() {
            write("/sys/bus/pci/drivers_probe".into(), self.address)?;
        }
        Ok(())
    }
}
