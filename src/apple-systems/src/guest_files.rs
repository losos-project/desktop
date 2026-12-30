//! iDroid's own files in a system, and the settings it starts with. All of
//! it is put in place before every start, so that it always is of this
//! program's version.

use std::{ffi::OsStr, fs, io, os::unix::fs::symlink, path::Path};

use crate::{
    helpers::Helpers, mac_files::MacFiles, places::Places, system::System, tool::Tool,
    tv_files::TvFiles,
};

/// A system's root before it starts.
pub struct GuestFiles<'a> {
    system: System,
    places: &'a Places,
}

impl<'a> GuestFiles<'a> {
    pub const fn new(system: System, places: &'a Places) -> Self {
        Self { system, places }
    }

    /// Each folder of iDroid's, and where the system looks for it.
    const fn placed() -> [(&'static str, &'static str); 4] {
        [
            (
                "audio/iDroidAudio.driver",
                "Library/Audio/Plug-Ins/HAL/iDroidAudio.driver",
            ),
            ("daemons", "usr/libexec"),
            ("hooks-ios", "usr/lib"),
            ("gamepad", "System/Library/HIDPlugins/ServiceFilters"),
        ]
    }

    /// Core Animation's deep pictures are twice the work without a graphics
    /// card.
    const fn shallow_settings() -> &'static str {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CAEnableDeepFramebuffer</key>
	<false/>
</dict>
</plist>
"#
    }

    pub fn place(&self) -> Result<(), String> {
        let root = self.places.root();
        match self.system {
            System::Ios | System::Ipados => Helpers::find()?.place(&root, Self::placed())?,
            System::Watchos => {}
            System::Tvos | System::Homeview => TvFiles::new(self.system, &root).place()?,
            System::MacosArm64 => MacFiles::new(&root).place()?,
        }
        self.fwprep("job", &[])?;
        if self.system.is_ios() {
            Self::shallow(&root).map_err(|error| error.to_string())?;
        }
        Self::time_zone(&root).map_err(|error| error.to_string())?;
        self.registry()?;
        if self.system.is_ios() {
            self.region()?;
        }
        Ok(())
    }

    fn fwprep(&self, verb: &str, more: &[&OsStr]) -> Result<(), String> {
        let root = self.places.root();
        let args = [OsStr::new(verb), OsStr::new("-root"), root.as_os_str()];
        Tool::new("fwprep", args.iter().chain(more)).run()
    }

    /// The description of the device's hardware, made again when this
    /// program's version makes it another way.
    fn registry(&self) -> Result<(), String> {
        let trees = fs::read_dir(self.places.firmware());
        let tree = trees
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|kind| kind == "im4p"));
        let tree: Vec<&OsStr> = tree.iter().map(|path| path.as_os_str()).collect();
        self.fwprep("registry", &tree)
    }

    /// Slovakia, in the person's own language.
    fn region(&self) -> Result<(), String> {
        let lang = std::env::var("LANG").unwrap_or_default();
        let language = Self::language(&lang);
        let locale = format!("{language}_SK");
        let languages = format!("{language}-SK");
        let settings = ["-locale", &locale, "-languages", &languages].map(OsStr::new);
        self.fwprep("locale", &settings)
    }

    /// `sk` of `sk_SK.UTF-8`, and English for `C.UTF-8` and what is no
    /// language.
    fn language(lang: &str) -> &str {
        lang.split(['_', '.', '@'])
            .next()
            .filter(|name| {
                matches!(name.len(), 2 | 3) && name.bytes().all(|b| b.is_ascii_lowercase())
            })
            .unwrap_or("en")
    }

    fn shallow(root: &Path) -> io::Result<()> {
        let folder = root.join("private/var/Managed Preferences/mobile");
        let file = folder.join(".GlobalPreferences.plist");
        if file.exists() {
            return Ok(());
        }
        fs::create_dir_all(&folder)?;
        fs::write(file, Self::shallow_settings())
    }

    /// This computer's time zone.
    fn time_zone(root: &Path) -> io::Result<()> {
        let here = fs::read_link("/etc/localtime").unwrap_or_default();
        let here = here.to_string_lossy();
        let zone = here
            .split_once("zoneinfo/")
            .map_or("Europe/Bratislava", |(_, zone)| zone);
        if !root.join("usr/share/zoneinfo.default").join(zone).is_file() {
            return Ok(());
        }
        let folder = root.join("private/var/db/timezone");
        fs::create_dir_all(&folder)?;
        let new = folder.join("localtime.new");
        // Left by a start that was cut short.
        let _ = fs::remove_file(&new);
        symlink(Path::new("/var/db/timezone/zoneinfo").join(zone), &new)?;
        fs::rename(&new, folder.join("localtime"))
    }
}

#[cfg(test)]
mod tests;
