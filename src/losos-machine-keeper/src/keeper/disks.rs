//! The machines' disks, which only what no machine has may leave.

use crate::{
    Error, Keeper, Result,
    definition::{Backing, Definition, Image, Place},
};

impl Keeper {
    /// Makes a disk; [`Volumes::create`] says how.
    ///
    /// # Errors
    /// As there.
    pub fn create_volume(&self, name: &str, bytes: u64, under: &str, image: &str) -> Result<()> {
        let _turn = self.turn();
        let under = match under {
            "" => None,
            under => Some((under, Image::read(image)?)),
        };
        self.volumes.create(name, bytes, under)
    }

    /// Deletes a disk that no machine has.
    ///
    /// # Errors
    /// One has it, or there is none.
    pub fn delete_volume(&self, name: &str) -> Result<()> {
        let _turn = self.turn();
        for machine in self.store.names()? {
            // One that is not readable may have it.
            let has = self
                .store
                .find(&machine)?
                .is_some_and(|xml| match Definition::read(&xml) {
                    Ok(machine) => machine.volumes().any(|volume| volume == name),
                    Err(_) => xml.contains(name),
                });
            if has {
                let has = format!("the machine {} has the disk {name}", machine.text());
                return Err(Error::Conflict(has));
            }
        }
        self.volumes.delete(name)
    }
}

impl Definition {
    /// The machines' disks that it has, and those under them.
    pub fn volumes(&self) -> impl Iterator<Item = &str> {
        self.devices()
            .disks()
            .iter()
            .flat_map(|disk| {
                disk.place()
                    .into_iter()
                    .chain(disk.backing().iter().map(Backing::place))
            })
            .filter_map(|place| match place {
                Place::Volume(name) => Some(name.as_str()),
                Place::File(_) | Place::Block(_) => None,
            })
    }
}
