//! What is mounted: a volume or a share, and the list of them.

use std::collections::BTreeMap;
use std::path::Path;

use losos_filesd::{mount_name, mount_options, volume_line, Share, Volume, MEDIA, VOLUMES};
use tracing::{info, warn};

use crate::devices::{probe, size_of};
use crate::network_shares::mount_share;
use crate::run;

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
    pub(super) fn volume(device: &str, taken: &[String]) -> Option<Self> {
        let volume = probe(device)?;
        let Some((fstype, options)) = mount_options(&volume.fstype) else {
            info!(device, fstype = volume.fstype, "not files; left alone");
            return None;
        };
        let name = mount_name(&volume, taken);
        let path = Path::new(MEDIA).join(&name);
        let _ = std::fs::create_dir_all(&path);
        let dev = format!("/dev/{device}");
        let target = path.to_string_lossy();
        if !run("mount", &["-t", fstype, "-o", options, &dev, &target]) {
            warn!(device, fstype, "cannot mount");
            let _ = std::fs::remove_dir(&path);
            return None;
        }
        info!(device, name, fstype, "mounted");
        Some(Self { name, volume })
    }
}

/// Writes the list of volumes, which the host asks for.
pub(super) fn write_volumes(mounted: &BTreeMap<String, Mounted>) {
    let text: String = mounted
        .values()
        .map(|m| volume_line(&m.name, &m.volume, size_of(&m.volume.device)))
        .collect();
    let partial = format!("{VOLUMES}.new");
    if let Err(e) = std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, VOLUMES))
    {
        warn!(error = %e, "cannot write the volume list");
    }
}
