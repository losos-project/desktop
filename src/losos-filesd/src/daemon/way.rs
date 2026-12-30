//! How a volume is mounted: to be written to, or only read where writing
//! could ruin what is on it.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use losos_filesd::{mount_options, Volume};
use tracing::info;

use crate::run;

/// How one volume is mounted.
pub(super) struct Way {
    device: String,
    fstype: &'static str,
    options: &'static str,
}

impl Way {
    /// The way for `volume`, or none if it holds no files.
    pub(super) fn of(volume: &Volume) -> Option<Self> {
        let (fstype, options) = mount_options(&volume.fstype)?;
        Some(Self {
            device: format!("/dev/{}", volume.device),
            fstype,
            options,
        })
    }

    /// Mounts it at `path`, and says whether it can only be read, or nothing
    /// if it could not be mounted. The kernel only reads an NTFS volume that was
    /// not let go of cleanly, but does not know a Windows that hibernates, as
    /// every shutdown with fast startup does.
    pub(super) fn mount(&self, path: &Path) -> Option<bool> {
        let target = path.to_string_lossy();
        let read_only = format!("ro,{}", self.options);
        let mount = |options: &str| {
            let args = ["-t", self.fstype, "-o", options, &self.device, &target];
            run("mount", &args)
        };
        if self.fstype == "ntfs3" && mount(&read_only) {
            if Self::is_hibernated(path) {
                info!(device = self.device, "Windows hibernates on it: read-only");
                return Some(true);
            }
            run("umount", &[&target]);
        }
        if mount(self.options) {
            return Some(self.options.starts_with("ro,"));
        }
        mount(&read_only).then_some(true)
    }

    /// Whether the Windows on the volume at `path` left what it was doing in
    /// its hibernation file, and will go on from there.
    fn is_hibernated(path: &Path) -> bool {
        let mut start = [0; 4];
        File::open(path.join("hiberfil.sys"))
            .and_then(|mut file| file.read_exact(&mut start))
            .is_ok_and(|()| start.eq_ignore_ascii_case(b"hibr"))
    }
}
