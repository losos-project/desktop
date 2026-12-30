//! iDroid's own files in a system, and the settings it starts with. All of
//! it is put in place before every start, so that it always is of this
//! program's version.

use std::{
    ffi::OsStr,
    fs, io,
    os::unix::fs::{PermissionsExt as _, symlink},
    path::{Path, PathBuf},
};

use crate::{places::Places, system::System, tool::Tool};

/// A system's root before it starts.
pub struct GuestFiles<'a> {
    pub system: System,
    pub places: &'a Places,
}

impl GuestFiles<'_> {
    /// Each folder of iDroid's, and where the system looks for it.
    const PLACED: [(&'static str, &'static str); 4] = [
        (
            "audio/iDroidAudio.driver",
            "Library/Audio/Plug-Ins/HAL/iDroidAudio.driver",
        ),
        ("daemons", "usr/libexec"),
        ("hooks-ios", "usr/lib"),
        ("gamepad", "System/Library/HIDPlugins/ServiceFilters"),
    ];

    /// Core Animation's deep pictures are twice the work without a graphics
    /// card.
    const SHALLOW: &'static str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CAEnableDeepFramebuffer</key>
	<false/>
</dict>
</plist>
"#;

    pub fn place(&self) -> Result<(), String> {
        let root = self.places.root();
        if self.system.has_helpers() {
            let helpers = PathBuf::from(
                std::env::var_os("APPLE_SYSTEMS_GUEST").ok_or("APPLE_SYSTEMS_GUEST is not set")?,
            );
            for (from, to) in Self::PLACED {
                Self::copy(&helpers.join(from), &root.join(to))
                    .map_err(|error| format!("{from}: {error}"))?;
            }
        }
        self.fwprep("job", &[])?;
        if self.system.has_helpers() {
            Self::shallow(&root).map_err(|error| error.to_string())?;
        }
        Self::time_zone(&root).map_err(|error| error.to_string())?;
        self.registry()?;
        if self.system.has_helpers() {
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

    /// Copies a folder's files over the ones there. Each is written beside
    /// its place first, so that one cut short is never half there.
    fn copy(from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let place = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                Self::copy(&entry.path(), &place)?;
                continue;
            }
            let mut name = entry.file_name();
            name.push(".new");
            let new = to.join(name);
            let bytes = fs::read(entry.path())?;
            fs::write(&new, &bytes)?;
            let mode = if Self::is_program(&bytes) {
                0o755
            } else {
                0o644
            };
            fs::set_permissions(&new, fs::Permissions::from_mode(mode))?;
            fs::rename(&new, &place)?;
        }
        Ok(())
    }

    /// Whether a file is Mach-O, for one processor or several.
    fn is_program(bytes: &[u8]) -> bool {
        bytes.starts_with(&[0xCF, 0xFA, 0xED, 0xFE]) || bytes.starts_with(&[0xCA, 0xFE, 0xBA, 0xBE])
    }

    fn shallow(root: &Path) -> io::Result<()> {
        let folder = root.join("private/var/Managed Preferences/mobile");
        let file = folder.join(".GlobalPreferences.plist");
        if file.exists() {
            return Ok(());
        }
        fs::create_dir_all(&folder)?;
        fs::write(file, Self::SHALLOW)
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
mod tests {
    use super::*;

    #[test]
    fn the_language_stays_the_persons() {
        assert_eq!(GuestFiles::language("sk_SK.UTF-8"), "sk");
        assert_eq!(GuestFiles::language("C.UTF-8"), "en");
        assert_eq!(GuestFiles::language(""), "en");
    }

    #[test]
    fn copies_programs_to_run() {
        let folder =
            std::env::temp_dir().join(format!("apple-systems-files-{}", std::process::id()));
        let (from, to) = (folder.join("from"), folder.join("to"));
        fs::create_dir_all(from.join("Some.plugin")).unwrap();
        fs::write(from.join("Some.plugin/Some"), [0xCF, 0xFA, 0xED, 0xFE, 1]).unwrap();
        fs::write(from.join("Some.plugin/Info.plist"), "text").unwrap();
        for _ in 0..2 {
            GuestFiles::copy(&from, &to).unwrap();
        }
        let mode = |name: &str| to.join(name).metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode("Some.plugin/Some"), 0o755);
        assert_eq!(mode("Some.plugin/Info.plist"), 0o644);
        fs::remove_dir_all(folder).unwrap();
    }
}
