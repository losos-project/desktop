//! Changing which machines there are, one change at a time.

mod disks;

use std::{
    fs, io,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use crate::{
    Error, Libvirt, Name, Note, Result, Store, Volumes, Wants,
    definition::{Definition, Extra, Firmware},
    edit::Edit,
    host::{FirmwareFiles, Tool},
    unit::Unit,
};

/// What changes which machines there are.
#[derive(Debug, Default)]
pub struct Keeper {
    /// Their definitions.
    pub store: Store,
    /// Their disks.
    pub volumes: Volumes,
    turn: Mutex<()>,
}

/// A definition someone asks to be kept, looked at but not kept yet.
#[derive(Clone, Debug)]
pub struct Proposal {
    /// Whose it is.
    pub name: Name,
    /// What it wants of the computer.
    pub wants: Wants,
    /// What the one before it had.
    pub before: Wants,
    /// Whom it says that it is for.
    pub person: Option<String>,
    xml: String,
    old: Option<String>,
}

impl Keeper {
    /// Looks at a definition: what it is of, and what it wants that the one
    /// before did not have.
    ///
    /// # Errors
    /// It is not readable, or asks for what no machine gets.
    pub fn propose(&self, xml: &str) -> Result<Proposal> {
        let machine = Definition::read(xml)?;
        let name = Name::new(&machine.name)?;
        let old = self.store.find(&name)?;
        // One that is not readable any more had nothing.
        let before = old.as_deref().map(Definition::read);
        let before = before.and_then(Result::ok);
        Ok(Proposal {
            name,
            wants: Wants::of(&machine),
            before: before.as_ref().map(Wants::of).unwrap_or_default(),
            person: machine.person,
            xml: xml.to_owned(),
            old,
        })
    }

    /// Keeps a definition that whoever proposed it may have kept.
    ///
    /// # Errors
    /// It is in another machine's way, or was changed meanwhile.
    pub fn define(&self, proposal: &Proposal) -> Result<()> {
        let _turn = self.turn();
        let name = &proposal.name;
        if self.store.find(name)? != proposal.old {
            let changed = format!("{} was changed meanwhile", name.text());
            return Err(Error::Conflict(changed));
        }
        let old = proposal.old.as_deref().map(Definition::read);
        let old = old.and_then(Result::ok);
        let uuid = match old.as_ref().and_then(|old| old.uuid.clone()) {
            Some(uuid) => uuid,
            None => Keeper::new_uuid()?,
        };
        let xml = Edit::complete(&proposal.xml, &uuid)?;
        let machine = Definition::read(&xml)?;
        self.is_alone(name, &machine)?;
        Keeper::has_own_variables(name, &machine, old.as_ref())?;
        self.store.write(name, &xml)
    }

    /// Removes a machine that does not run, and what only it had: its
    /// firmware's variables and its TPM. Its disks stay.
    ///
    /// # Errors
    /// It runs, or there is none.
    pub fn remove(&self, name: &Name) -> Result<()> {
        let _turn = self.turn();
        let xml = self.store.read(name)?;
        if Unit::is_active(name) {
            return Err(Error::Conflict(format!("{} runs", name.text())));
        }
        // One that is not readable any more can be removed all the same.
        if let Ok(machine) = Definition::read(&xml) {
            FirmwareFiles::forget(name, &machine.board.firmware)?;
            if machine.devices.has(Extra::Tpm)
                && let Some(uuid) = &machine.uuid
            {
                Keeper::delete_all(&Unit::tpm_state(uuid)?)?;
            }
        }
        if self.store.has(name, Note::Carried) {
            // Or it would be taken over again.
            Libvirt::default().forget(name)?;
        }
        self.store.forget(name)
    }

    /// Whether no other machine has its UUID or one of its MAC addresses, by
    /// which its TPM and its address on the network are found.
    fn is_alone(&self, name: &Name, machine: &Definition) -> Result<()> {
        for other in self.store.names()? {
            if other == *name {
                continue;
            }
            let Some(Ok(has)) = self.store.find(&other)?.as_deref().map(Definition::read) else {
                continue;
            };
            let same = |a: &str| has.macs().any(|b| a.eq_ignore_ascii_case(b));
            let uuid = has.uuid.as_deref().zip(machine.uuid.as_deref());
            if uuid.is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)) || machine.macs().any(same) {
                return Err(Error::Conflict(format!(
                    "the machine {} has the same UUID or MAC address",
                    other.text()
                )));
            }
        }
        Ok(())
    }

    /// Whether the firmware variables it names are its own.
    fn has_own_variables(name: &Name, new: &Definition, old: Option<&Definition>) -> Result<()> {
        let of = |machine: &Definition| match &machine.board.firmware {
            Firmware::Uefi { variables, .. } => variables.clone(),
            Firmware::Bios | Firmware::Kernel { .. } => None,
        };
        match of(new) {
            Some(file)
                if Wants::is_own_variables(&file)
                    && file != FirmwareFiles::own(name)
                    && old.and_then(of).as_ref() != Some(&file) =>
            {
                Err(Error::Conflict(format!("{file} is not this machine's")))
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn turn(&self) -> MutexGuard<'_, ()> {
        // Nothing is kept in it that a panic could have left half done.
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn new_uuid() -> Result<String> {
        let file = "/proc/sys/kernel/random/uuid";
        let uuid = fs::read_to_string(file).map_err(Error::file(file))?;
        Ok(uuid.trim().to_owned())
    }

    fn delete_all(folder: &Path) -> Result<()> {
        match fs::remove_dir_all(folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done.map_err(Error::file(folder.display())),
        }
    }

    /// Starts the machines that start with the computer, and those that ran
    /// when it was turned off.
    ///
    /// # Errors
    /// The definitions are not readable.
    pub fn resume(&self) -> Result<()> {
        for name in self.store.names()? {
            if self.store.has(&name, Note::Autostart) || self.store.has(&name, Note::Resume) {
                Tool::attempt("systemctl", &["start", "--no-block", &name.unit()]);
            }
        }
        Ok(())
    }
}
