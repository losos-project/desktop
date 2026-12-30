//! A look at the machine's disks before QEMU has them.

use std::path::Path;

use crate::{
    Error, Result,
    definition::{Definition, Image, Place},
    qcow2::Qcow2,
    unit::Unit,
};

impl Unit {
    /// Whether each disk's definition says what the disk is a layer over, if
    /// it is one. QEMU goes by the definition alone, and the machine would
    /// read nothing where its files are.
    pub(crate) fn are_whole(machine: &Definition) -> Result<()> {
        for disk in &machine.devices.disks {
            let lowest = disk.backing.last();
            let image = lowest.map_or(disk.image, |layer| layer.image);
            let place = lowest.map(|layer| &layer.place).or(disk.place.as_ref());
            let Some(Place::Volume(_) | Place::File(_)) = place else {
                continue;
            };
            let path = place.map(Place::path).unwrap_or_default();
            if image == Image::Qcow2
                && let Some((under, _)) = Qcow2::read(Path::new(&path))?.under
            {
                return Err(Error::Conflict(format!(
                    "{path} is a layer over {under}, which the machine's definition does not say"
                )));
            }
        }
        Ok(())
    }
}
