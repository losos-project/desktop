//! Where templates, CDs and machines' disks are kept.

use std::{fs::File, path::Path};

use losos_machines::Keeper;
use miette::{IntoDiagnostic, WrapErr};
use tracing::info;

use crate::DiskFormat;

/// The machines' disks, which the keeper has: root's, and never opened by
/// who asks for them.
pub struct Store<'a> {
    keeper: &'a Keeper,
}

impl<'a> Store<'a> {
    /// The disks this keeper has.
    #[must_use]
    pub fn of(keeper: &'a Keeper) -> Self {
        Self { keeper }
    }

    /// Whether there is a disk called `name`.
    ///
    /// # Errors
    /// The keeper refuses.
    pub fn has(&self, name: &str) -> miette::Result<bool> {
        let disks = self.keeper.disks().into_diagnostic()?;
        Ok(disks.iter().any(|(disk, _)| disk == name))
    }

    /// Make a disk of `bytes`, which reads what is not written to it from the
    /// disk `under`, in its format, or is empty without one.
    ///
    /// # Errors
    /// The keeper refuses.
    pub fn create(
        &self,
        name: &str,
        bytes: u64,
        under: Option<(&str, DiskFormat)>,
    ) -> miette::Result<()> {
        self.keeper
            .create_disk(
                name,
                bytes,
                under.map(|(disk, format)| (disk, format.name())),
            )
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot make the disk {name}"))
    }

    /// Copy `image` in as the disk `name`, byte for byte. It is opened here,
    /// as whoever asks: the keeper reads no file of its own finding.
    ///
    /// # Errors
    /// The image cannot be read, or the keeper refuses.
    pub fn import(&self, name: &str, image: &Path) -> miette::Result<()> {
        let file = File::open(image)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot open {}", image.display()))?;
        info!("copy {}", image.display());
        self.keeper
            .import_disk(name, &file)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot copy {}", image.display()))
    }

    /// Delete the disk `name`.
    ///
    /// # Errors
    /// The keeper refuses.
    pub fn delete(&self, name: &str) -> miette::Result<()> {
        self.keeper
            .delete_disk(name)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot delete the disk {name}"))
    }
}
