//! The storage pool: where templates, CDs and machines' disks are kept.

use std::{fs::File, path::Path};

use losos_libvirt::{Connection, ErrorCode, Pool, Sparse, Volume};
use miette::{IntoDiagnostic, WrapErr};
use tracing::info;

use crate::{DiskFormat, Names, VolumeXml};

/// The pool machines use, on one connection.
pub struct Store<'a> {
    pub connection: &'a Connection,
    pool: Pool,
}

impl<'a> Store<'a> {
    /// Open the pool machines are kept in.
    ///
    /// # Errors
    /// The pool does not exist, or the daemon refuses.
    pub fn open(connection: &'a Connection) -> miette::Result<Self> {
        let pool = connection
            .lookup_pool_by_name(Names::POOL)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot open the {} storage pool", Names::POOL))?;
        Ok(Self { connection, pool })
    }

    /// The volume called `name`, if the pool has one.
    ///
    /// # Errors
    /// The daemon refuses.
    pub fn find(&self, name: &str) -> miette::Result<Option<Volume>> {
        match self.connection.lookup_volume_by_name(&self.pool, name) {
            Ok(volume) => Ok(Some(volume)),
            Err(error) if error.is(ErrorCode::NoStorageVol) => Ok(None),
            Err(error) => Err(error).into_diagnostic(),
        }
    }

    /// Make a volume from its XML.
    ///
    /// # Errors
    /// The daemon refuses.
    pub fn create(&self, xml: &str) -> miette::Result<Volume> {
        self.connection
            .create_volume(&self.pool, xml)
            .into_diagnostic()
            .wrap_err("cannot make a volume")
    }

    /// Delete `volume`.
    ///
    /// # Errors
    /// The daemon refuses.
    pub fn delete(&self, volume: &Volume) -> miette::Result<()> {
        self.connection
            .delete_volume(volume)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot delete the volume {}", volume.name))
    }

    /// Make a volume of the image's own length and format, and upload the
    /// image into it byte for byte: libvirt has no "import this file" for a
    /// pool, and uploading is what lets a daemon running as another user own
    /// the result without reading the user's files. Holes in an image stay
    /// holes in the pool.
    ///
    /// The volume is made first and handed back with the upload's outcome, so
    /// a caller can take it back when the upload fails.
    ///
    /// # Errors
    /// The volume cannot be made, the image cannot be read, or the daemon
    /// refuses.
    pub fn upload(
        &self,
        name: &str,
        image: &Path,
        size: u64,
        format: DiskFormat,
    ) -> miette::Result<(Volume, miette::Result<()>)> {
        let volume = self.create(&VolumeXml::plain(name, size, format))?;
        let sent = File::open(image)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot open {}", image.display()))
            .and_then(|mut file| {
                info!("upload {}", image.display());
                self.connection
                    .upload_volume(&volume, &mut file, Sparse::Yes)
                    .into_diagnostic()
                    .wrap_err_with(|| format!("cannot upload {}", image.display()))
            });
        Ok((volume, sent))
    }

    /// Make libvirt look at the pool again: a volume's size and format are
    /// what its first bytes say, and libvirt reads them only then.
    ///
    /// # Errors
    /// The daemon refuses.
    pub fn refresh(&self) -> miette::Result<()> {
        self.connection
            .refresh_pool(&self.pool)
            .into_diagnostic()
            .wrap_err("cannot refresh the storage pool")
    }
}
