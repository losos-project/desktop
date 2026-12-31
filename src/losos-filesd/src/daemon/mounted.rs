//! What is mounted: a volume or a share, and the list of them.

use std::collections::BTreeMap;
use std::path::Path;

use losos_filesd::{mount_name, Lock, Share, Volume, VolumeList, MEDIA, VOLUMES};
use tracing::{info, warn};

use super::way::Way;
use crate::devices::{probe, size_of};
use crate::network_shares::mount_share;
use crate::unlocked::Unlocked;

/// A volume or a share that is mounted, under its name in the media folder.
pub(super) struct Mounted {
    pub(super) name: String,
    volume: Volume,
}

impl Mounted {
    /// Mounts `share`, whose device is `device`, if its server lets it.
    pub(super) fn share(device: &str, share: &Share) -> Option<Self> {
        if !mount_share(share) {
            return None;
        }
        let name = share.name.clone();
        info!(name, source = share.source, "share mounted");
        Some(Self {
            volume: Volume {
                device: device.to_owned(),
                label: name.clone(),
                uuid: String::new(),
                fstype: share.fstype.clone(),
            },
            name,
        })
    }

    /// Mounts the volume on `device` if it holds files, under a name that is
    /// not one of those `taken`.
    ///
    /// # Errors
    /// The volume, when it is encrypted or could not be mounted.
    pub(super) fn volume(device: &str, taken: &[String]) -> Result<Option<Self>, Volume> {
        let is_unlocked = Unlocked::of(device).is_some();
        let nothing = || Volume {
            device: device.to_owned(),
            label: String::new(),
            uuid: String::new(),
            fstype: String::new(),
        };
        let Some(volume) = probe(device).or_else(|| is_unlocked.then(nothing)) else {
            return Ok(None);
        };
        let Some(way) = Way::of(&volume) else {
            info!(device, fstype = volume.fstype, "not files; left alone");
            let is_told = is_unlocked || Lock::of(&volume.fstype).is_some();
            return if is_told { Err(volume) } else { Ok(None) };
        };
        let name = mount_name(&volume, taken);
        let path = Path::new(MEDIA).join(&name);
        let _ = std::fs::create_dir_all(&path);
        let Some(read_only) = way.mount(&path) else {
            warn!(device, fstype = volume.fstype, "cannot mount");
            let _ = std::fs::remove_dir(&path);
            return Err(volume);
        };
        info!(device, name, fstype = volume.fstype, read_only, "mounted");
        Ok(Some(Self { name, volume }))
    }

    /// What the drive that has `device` calls itself: the serial of the USB
    /// device it is, empty for a drive that is none or has none.
    fn serial(device: &str) -> String {
        let unlocked = Unlocked::of(device);
        let drive = unlocked.as_ref().map_or(device, Unlocked::encrypted);
        let sys = std::fs::canonicalize(format!("/sys/class/block/{drive}")).unwrap_or_default();
        sys.ancestors()
            .find(|dir| dir.join("idVendor").exists())
            .and_then(|usb| std::fs::read_to_string(usb.join("serial")).ok())
            .map_or_else(String::new, |serial| serial.trim().to_owned())
    }
}

/// Writes the list of volumes, which the host asks for: those that are
/// mounted, and those that could not be.
pub(super) fn write_volumes(mounted: &BTreeMap<String, Mounted>, refused: &[Volume]) {
    let mut list = VolumeList::default();
    let named = mounted.values().map(|m| (m.name.as_str(), &m.volume));
    for (name, volume) in named.chain(refused.iter().map(|volume| ("", volume))) {
        let device = &volume.device;
        list.add(name, volume, size_of(device), &Mounted::serial(device));
    }
    let partial = format!("{VOLUMES}.new");
    if let Err(e) =
        std::fs::write(&partial, list.text()).and_then(|()| std::fs::rename(&partial, VOLUMES))
    {
        warn!(error = %e, "cannot write the volume list");
    }
}
