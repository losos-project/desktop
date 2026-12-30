//! What tvOS and HomeView, which is tvOS on a touchscreen, get of iDroid's.

use std::{ffi::OsStr, fs, io, path::Path};

use crate::{helpers::Helpers, system::System, tool::Tool};

/// The root of one of the two, before it starts.
pub struct TvFiles<'a> {
    system: System,
    root: &'a Path,
}

impl<'a> TvFiles<'a> {
    pub const fn new(system: System, root: &'a Path) -> Self {
        Self { system, root }
    }

    pub fn place(&self) -> Result<(), String> {
        let helpers = Helpers::find()?;
        // After some starts that were cut short, the system would look for
        // broken hardware instead.
        let starts = "private/var/mobile/Library/Caches/com.apple.PreBoard/BootCount";
        // Not there after a start that ended well.
        let _ = fs::remove_file(self.root.join(starts));
        if self.system.has_installer() {
            let folders = [("daemons-tv", "usr/libexec"), ("hooks-tvos", "usr/lib")];
            helpers.place(self.root, folders)?;
            self.sound(&helpers)?;
        }
        // Its half of the graphics host, made of the one for watchOS.
        let bundle = "System/Library/Extensions/reims-graphics.bundle";
        self.convert(
            "tv-graphics",
            &helpers.path("gpu-watch/reims-graphics.bundle"),
            bundle,
        )
    }

    /// The sound driver, made of the one for iOS.
    fn sound(&self, helpers: &Helpers) -> Result<(), String> {
        let from = helpers.path("audio/iDroidAudio.driver");
        let to = "Library/Audio/Plug-Ins/HAL/iDroidAudio.driver";
        self.convert(
            "tv-binary",
            &from.join("iDroidAudio"),
            &format!("{to}/iDroidAudio"),
        )?;
        Self::describe(
            &from.join("Info.plist"),
            &self.root.join(to).join("Info.plist"),
        )
        .map_err(|error| format!("iDroidAudio.driver: {error}"))
    }

    fn convert(&self, verb: &str, from: &Path, to: &str) -> Result<(), String> {
        let to = self.root.join(to);
        Tool::new(
            "fwprep",
            [OsStr::new(verb), from.as_os_str(), to.as_os_str()],
        )
        .run()
    }

    fn describe(from: &Path, to: &Path) -> io::Result<()> {
        let text = fs::read_to_string(from)?;
        let new = to.with_extension("new");
        fs::write(
            &new,
            text.replace("<string>iPhoneOS</string>", "<string>AppleTVOS</string>"),
        )?;
        fs::rename(new, to)
    }
}
