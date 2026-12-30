//! What a machine's start needs to know of the computer, or ask of it.

use std::{
    env, fs,
    io::{Read, Seek, Write},
    os::unix::fs::{OpenOptionsExt, fchown},
    path::Path,
};

use rustix::fs::{FlockOperation, flock};

use crate::{
    Error, Result,
    definition::{Definition, Place, Screen},
    host::Tool,
    unit::Unit,
};

impl Unit {
    /// The account systemd has for this start.
    pub(crate) fn user(&self) -> Result<u32> {
        let unit = self.name.unit();
        let user = Tool::run("systemctl", &["show", "-P", "UID", &unit])?;
        user.parse()
            .ok()
            .filter(|&user| user != 0 && user != u32::MAX)
            .ok_or_else(|| Error::Program(format!("{unit} has no account of its own")))
    }

    /// Tells what keeps the machines apart on their network of `operations`,
    /// with what runs (nixos/modules/machine-labels.nix).
    pub(crate) fn label(&self, operations: &[&str], running: &str) -> Result<()> {
        let Ok(labels) = env::var("LOSOS_MACHINE_LABELS") else {
            return Ok(());
        };
        operations.iter().try_for_each(|operation| {
            let arguments = ["hook", self.name.text(), operation];
            Tool::tell(&labels, &arguments, running)
        })
    }

    /// Has the unit reach what a machine has and most do not, and nothing
    /// that the machine of its last start had. Its account may open them only
    /// where this program lets it.
    pub(crate) fn allow(&self, machine: &Definition) -> Result<()> {
        let devices = machine.devices();
        let common = ["", "/dev/kvm rw", "/dev/net/tun rw", "/dev/vhost-net rw"];
        let common = common.iter().map(|device| format!("DeviceAllow={device}"));
        let mut allowed: Vec<String> = common.collect();
        let mut allow = |device: &str| allowed.push(format!("DeviceAllow={device} rw"));
        for disk in devices.disks() {
            if let Some(Place::Block(path)) = disk.place() {
                allow(path);
            }
        }
        for input in devices.evdev() {
            allow(input.path());
        }
        if !devices.usb().is_empty() {
            allow("char-usb_device");
        }
        if !devices.pci().is_empty() {
            allow("char-vfio");
            allow("/dev/vfio/vfio");
        }
        if matches!(devices.screen(), Screen::Card { .. }) {
            allow("char-drm");
        }
        if devices.vsock().is_some() {
            allow("/dev/vhost-vsock");
        }
        let unit = self.name.unit();
        let mut arguments = vec!["set-property", "--runtime", unit.as_str()];
        arguments.extend(allowed.iter().map(String::as_str));
        Tool::run("systemctl", &arguments).map(drop)
    }

    /// Memory that the machine shares with the computer: its own account's
    /// and the administrators', as gaming.nix made it.
    pub(crate) fn share(name: &str, size: u64, user: u32) -> Result<()> {
        let path = Path::new("/dev/shm").join(name);
        let what = || Error::file(path.display());
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o660)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits().cast_signed())
            .open(&path)
            .map_err(what())?;
        file.set_len(size).map_err(what())?;
        fchown(&file, Some(user), None).map_err(what())
    }

    /// A vsock address that no machine has had since the computer started:
    /// a connection from the one before must not count as this one's.
    pub(crate) fn address() -> Result<u32> {
        let path = Path::new("/run/losos-machine-keeper/next-address");
        let what = || Error::file(path.display());
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(what())?;
        }
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(path)
            .map_err(what())?;
        flock(&file, FlockOperation::LockExclusive)
            .map_err(|error| Error::File(path.display().to_string(), error.into()))?;
        let mut text = String::new();
        file.read_to_string(&mut text).map_err(what())?;
        // The OS's own machines are below, and people's Agents far above.
        let address = text.trim().parse().unwrap_or(100_000);
        if address >= 1_000_000 {
            return Err(Error::Conflict(
                "the PC has started too many machines".to_owned(),
            ));
        }
        file.set_len(0).map_err(what())?;
        file.rewind().map_err(what())?;
        write!(file, "{}", address + 1).map_err(what())?;
        Ok(address)
    }
}
