//! Machines that libvirt kept: their definitions come here, and their disks,
//! variables and TPMs stay where they are, which is where a computer that goes
//! back to a version with libvirt finds them.

mod libvirt;

use std::{collections::BTreeSet, fs};

use crate::{
    Error, Keeper, Name, Note, Result,
    definition::{Backing, Definition, Disk, Image, Place},
    edit::Edit,
    qcow2::Qcow2,
};
pub use libvirt::Libvirt;

impl Keeper {
    /// Takes over every machine that libvirt kept but `but`, and the OS's own
    /// for a person: what starts those defines them anew.
    ///
    /// # Errors
    /// libvirt's definitions are not readable, or could not be kept.
    pub fn carry(&self, libvirt: &Libvirt, but: &[&str]) -> Result<()> {
        let _turn = self.turn();
        // One that asks for what no machine gets here is listed too, and
        // starting it says so.
        let machines = libvirt.machines()?;
        // What a machine writes itself is nothing for another to be over.
        let own: BTreeSet<String> = machines
            .iter()
            .filter_map(|(_, xml)| Definition::read(xml).ok())
            .flat_map(|machine| machine.devices().disks().to_vec())
            .filter_map(|disk| match disk.place() {
                Some(Place::Volume(name)) if !disk.cd() => Some(name.clone()),
                _ => None,
            })
            .collect();
        for (name, xml) in machines {
            if but.contains(&name.text()) || !self.is_missing(&name)? {
                continue;
            }
            let uuid = match Definition::read(&xml) {
                Ok(machine) if machine.service() && machine.person().is_some() => continue,
                Ok(machine) => machine.uuid().map(str::to_owned),
                Err(error) => {
                    tracing::warn!("{}: {error}", name.text());
                    None
                }
            };
            let layered = self.layered(&xml, &own);
            if let Err(error) = &layered {
                tracing::warn!("{}: {error}", name.text());
            }
            self.store()
                .write(&name, layered.as_ref().unwrap_or(&xml))?;
            self.store().note(&name, Note::Carried, true)?;
            self.store()
                .note(&name, Note::Autostart, libvirt.starts(&name))?;
            let ran = libvirt.ran(uuid.as_deref());
            self.store().note(&name, Note::Resume, ran)?;
            libvirt.rest(&name, uuid.as_deref())?;
            tracing::info!("took over the machine {}", name.text());
        }
        Ok(())
    }

    /// Whether there is no such machine, or one that an earlier version took
    /// over without knowing what to do with it.
    fn is_missing(&self, name: &Name) -> Result<bool> {
        Ok(match self.store().find(name)? {
            None => true,
            Some(xml) => self.store().has(name, Note::Carried) && Definition::read(&xml).is_err(),
        })
    }

    /// The definition with what its disks are layers over written in it.
    fn layered(&self, xml: &str, own: &BTreeSet<String>) -> Result<String> {
        let mut xml = xml.to_owned();
        let machine = Definition::read(&xml)?;
        for (index, disk) in machine.devices().disks().iter().enumerate() {
            let layers = self.under(disk, own)?;
            if !layers.is_empty() {
                xml = Edit::layered(&xml, index, &layers)?;
            }
        }
        Ok(xml)
    }

    /// The layers under `disk`, as the images say, each of which must be among
    /// the machines' disks and no machine's own.
    fn under(&self, disk: &Disk, own: &BTreeSet<String>) -> Result<Vec<Backing>> {
        let mut layers = Vec::new();
        let Some(Place::Volume(name)) = disk.place() else {
            return Ok(layers);
        };
        if !disk.backing().is_empty() {
            return Ok(layers);
        }
        let (mut path, mut image) = (self.volumes().path(name)?, disk.image());
        while image == Image::Qcow2 {
            let Some((under, format)) = Qcow2::read(&path)?.under() else {
                break;
            };
            let place = Place::at(&under)?;
            let Place::Volume(name) = &place else {
                return Err(Error::Conflict(format!("a disk is a layer over {under}")));
            };
            if own.contains(name) || layers.len() > 8 {
                return Err(Error::Conflict(format!("a disk is a layer over {under}")));
            }
            path = self.volumes().path(name)?;
            if !fs::symlink_metadata(&path).is_ok_and(|under| under.is_file()) {
                return Err(Error::Conflict(format!("the disk {under} is not there")));
            }
            image = match format {
                Some(image) => image,
                None => Qcow2::format(&path)?,
            };
            layers.push(Backing::new(place, image));
        }
        Ok(layers)
    }
}
