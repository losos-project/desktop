//! What macOS gets of iDroid's before each start.

use std::{fs, os::unix::fs::symlink, path::Path};

use crate::{helpers::Helpers, system::System};

/// The root of a Mac, before it starts.
pub struct MacFiles<'a>(&'a Path);

impl<'a> MacFiles<'a> {
    pub const fn new(root: &'a Path) -> Self {
        Self(root)
    }

    /// The display of `system` when it is a Mac's, as `ikernel` and `fwprep`
    /// read it: its pixels, and how many of them an inch has.
    pub fn panel(system: System) -> Option<String> {
        let (width, height) = system.metal_display()?;
        system.is_mac().then(|| format!("{width}x{height}@160"))
    }

    pub fn place(&self) -> Result<(), String> {
        Helpers::find()?.place(
            self.0,
            [
                (
                    "audio-mac/iDroidAudio.driver",
                    "Library/Audio/Plug-Ins/HAL/iDroidAudio.driver",
                ),
                ("daemons-mac", "usr/libexec"),
                (
                    "gpu-mac/reims-graphics.bundle",
                    "System/Library/Extensions/reims-graphics.bundle",
                ),
            ],
        )?;
        let panel = Self::panel(System::MacosArm64).unwrap_or_default();
        // `fwprep` looks for it beside the root.
        fs::write(self.0.with_file_name("mac-panel"), panel)
            .map_err(|error| format!("mac-panel: {error}"))?;
        self.time_zone()
            .map_err(|error| format!("its time zone: {error}"))
    }

    /// The Mac's own link to its time zone, which leads to the one that every
    /// system of Apple's has.
    fn time_zone(&self) -> std::io::Result<()> {
        let link = self.0.join("private/etc/localtime");
        let zone = Path::new("/var/db/timezone/localtime");
        if fs::read_link(&link).is_ok_and(|to| to == zone) {
            return Ok(());
        }
        fs::create_dir_all(self.0.join("private/etc"))?;
        // Apple's own link.
        let _ = fs::remove_file(&link);
        symlink(zone, link)
    }
}

#[cfg(test)]
mod tests;
