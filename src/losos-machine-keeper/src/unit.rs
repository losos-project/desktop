//! A machine's start and its end, as root: the parts of its unit that come
//! before and after QEMU (nixos/modules/machine-keeper.nix).

mod ask;
mod disks;
mod host;
mod identity;
mod qemu;
mod tpm;

use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, chown},
    path::{Path, PathBuf},
};

use crate::{
    Error, Name, Note, Order, Result, Store,
    arguments::{Arguments, Given},
    definition::{Definition, Extra, Trait},
    edit::Edit,
    host::{FirmwareFiles, Notify, PciDevice, Ports, Tool, UsbNodes},
};

/// A machine's unit.
pub struct Unit {
    name: Name,
    store: Store,
}

impl Unit {
    /// The unit whose instance is `instance`.
    ///
    /// # Errors
    /// It is no machine's.
    pub fn of(instance: &str) -> Result<Unit> {
        Ok(Unit {
            name: Name::of_instance(instance)?,
            store: Store::default(),
        })
    }

    /// The folder for its sockets, which systemd makes.
    fn folder(&self) -> PathBuf {
        Path::new("/run/losos-vm").join(self.name.instance())
    }

    /// Where a viewer finds its screen: a folder of its own, as systemd keeps
    /// the other out of everyone's reach.
    fn screen(&self) -> PathBuf {
        Path::new("/run/losos-machine-screens").join(self.name.screen())
    }

    fn record(&self) -> PathBuf {
        Path::new("/run/losos-machines").join(format!("{}.xml", self.name.text()))
    }

    /// The order it starts QEMU by.
    #[must_use]
    pub fn order(&self) -> PathBuf {
        self.folder().join("order.json")
    }

    /// Makes everything ready for QEMU, and hands over its files.
    ///
    /// # Errors
    /// The machine cannot be started as its definition asks.
    pub fn prepare(&self) -> Result<()> {
        let xml = self.store.read(&self.name)?;
        let machine = Definition::read(&xml)?;
        Unit::are_whole(&machine)?;
        let user = self.user()?;
        self.allow(&machine)?;
        for pci in &machine.devices.pci {
            PciDevice::at(&pci.address).take(user)?;
        }
        if let Some((name, size)) = &machine.devices.shared {
            Unit::share(name, size << 20, user)?;
        }
        let ports = machine.devices.cards.iter();
        let ports = ports
            .map(|card| Ports::make(card, user))
            .collect::<Result<Vec<_>>>()?;
        if machine.devices.has(Extra::Tpm) {
            self.start_tpm(machine.uuid.as_deref())?;
        }
        let screen = self.screen();
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&screen)
            .and_then(|()| chown(&screen, Some(user), None))
            .map_err(Error::file(screen.display()))?;
        let qemu = env::var("LOSOS_QEMU").unwrap_or_else(|_| "/usr".to_owned());
        let share = Path::new(&qemu).join("share/qemu");
        let cid = match machine.devices.vsock {
            Some((Some(fixed), _)) => Some(fixed),
            Some((None, _)) => Some(Unit::address()?),
            None => None,
        };
        let given = Given {
            kvm: Path::new("/dev/kvm").exists(),
            folder: self.folder().display().to_string(),
            screen: screen.display().to_string(),
            firmware: FirmwareFiles { qemu: &share }.of(&self.name, &machine.board.firmware)?,
            cid,
            ports,
            usb: UsbNodes::find(&machine.devices.usb)?,
            tpm: machine.devices.has(Extra::Tpm).then(|| self.tpm()),
            key: machine
                .is_locked()
                .then(|| format!("/run/losos-machine-keys/{}", self.name.text())),
            identity: if machine.board.is(Trait::HostIdentity) {
                Unit::identity()
            } else {
                Vec::new()
            },
        };
        let arguments = Arguments::of(&machine, &given)?;
        Notify::open()?.hand_over(&arguments.files)?;
        let order = Order {
            program: format!("{qemu}/bin/qemu-system-x86_64"),
            words: arguments.words,
        };
        let file = self.order();
        fs::write(&file, order.text()).map_err(Error::file(file.display()))?;
        // Last: whoever asks which machines run finds it from here on.
        let running = Edit::running(&xml, given.cid, &given.ports)?;
        self.label(&["prepare", "started"], &running)?;
        let record = self.record();
        fs::write(&record, running).map_err(Error::file(record.display()))
    }

    /// Takes away what [`Unit::prepare`] made, once QEMU has ended.
    ///
    /// # Errors
    /// The definition is not readable any more.
    pub fn ended(&self) -> Result<()> {
        let kept = self.store.find(&self.name)?;
        let machine = kept.as_deref().map(Definition::read);
        // One that ends with the computer starts again with it, except one
        // whose key someone brings. First, as the computer waits for no one.
        if let Some(machine) = &machine {
            let state = Tool::run("systemctl", &["show", "-P", "SystemState"]);
            let stopping = state.is_ok_and(|state| state == "stopping");
            let locked = machine.as_ref().is_ok_and(Definition::is_locked);
            let noted = self
                .store
                .note(&self.name, Note::Resume, stopping && !locked);
            if let Err(error) = noted {
                tracing::warn!("{error}");
            }
        }
        let record = self.record();
        if let Ok(ran) = fs::read_to_string(&record) {
            if let Err(error) = self.label(&["stopped"], &ran) {
                tracing::warn!("{error}");
            }
            fs::remove_file(&record).map_err(Error::file(record.display()))?;
        }
        let _ = fs::remove_dir_all(self.screen());
        let Some(machine) = machine.transpose()? else {
            return Ok(());
        };
        for mac in machine.macs() {
            Ports::remove(&Ports::name(mac));
        }
        for pci in &machine.devices.pci {
            PciDevice::at(&pci.address).give_back();
        }
        if machine.devices.has(Extra::Tpm) {
            self.end_tpm(machine.uuid.as_deref())?;
        }
        if let Some((name, size)) = &machine.devices.shared {
            Unit::share(name, size << 20, 0)?;
        }
        Ok(())
    }
}
