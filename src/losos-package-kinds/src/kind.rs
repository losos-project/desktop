//! What a file is, told from what is in it. Its name says nothing sure.

use std::{fs::File, io};

mod words;

use crate::{bytes::Bytes, disc::Disc, holds::Holds, program::Program, system::System, zip::Names};

/// A package, or something that people take for one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Exe,
    Msi,
    Msix,
    MsixBundle,
    Apk,
    Ipa,
    /// An `.ipa` as well, for Apple TV.
    TvApp,
    MacZip,
    Dmg,
    Pkg,
    Flatpak,
    FlatpakRef,
    /// A Windows file that is no program Windows here can run.
    NotRun(Program),
    /// Several packages of one Android app.
    ApkParts,
    Deb,
    Rpm,
    AppImage,
    Snap,
    Jar,
    /// A program for Linux, by itself.
    LinuxProgram,
    /// The image of a disc, such as an `.iso`.
    Disc(Holds),
    /// Any other archive with packages in it.
    Archive(Holds),
    Unknown,
}

impl Kind {
    /// What a compound file, such as a Word document of before 2007, has at
    /// its start, and the class of one that is an installer.
    const fn compound_marks() -> (&'static [u8], &'static [u8]) {
        (
            b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1",
            b"\x84\x10\x0c\0\0\0\0\0\xc0\0\0\0\0\0\0\x46",
        )
    }

    /// # Errors
    /// If the file cannot be read.
    pub fn of(file: &File) -> io::Result<Self> {
        let size = file.metadata()?.len();
        let head = Bytes::read(file, 0, 4096);
        let start = Bytes::new(&head);
        // An image of a disk, which can start as anything, ends in this.
        let trailer = Bytes::read(file, size.saturating_sub(512), 4);
        Ok(match () {
            () if start.has(0, b"MZ") => match Program::of(file, &head) {
                Program::Runs => Self::Exe,
                other => Self::NotRun(other),
            },
            () if start.has(0, Self::compound_marks().0) => Self::compound(file, start),
            () if start.has(0, b"PK\x03\x04") => {
                Names::of(file, size).map_or(Self::Unknown, |names| Self::zip(file, &names))
            }
            () if start.has(0, b"xar!") => Self::Pkg,
            () if start.has(0, b"encrcdsa") || trailer == b"koly" => Self::Dmg,
            () if start.has(0, b"flatpak\0") => Self::Flatpak,
            () if start.has(0, b"!<arch>\ndebian-binary") => Self::Deb,
            () if start.has(0, b"\xed\xab\xee\xdb") => Self::Rpm,
            () if start.has(0, b"hsqs") => Self::Snap,
            () if start.has(0, b"\x7fELF") && start.has(8, b"AI") => Self::AppImage,
            () if start.has(0, b"\x7fELF") => Self::LinuxProgram,
            () => match Disc::of(file) {
                Some(disc) => Self::Disc(disc.holds()),
                None => Self::text(&head),
            },
        })
    }

    /// The compound file's first folder is where its class is.
    fn compound(file: &File, start: Bytes) -> Self {
        let class = || {
            let shift = start.number::<2>(30).filter(|shift| *shift < 20)?;
            let sector = start.number::<4>(48)?;
            Some(Bytes::read(file, ((sector + 1) << shift) + 80, 16))
        };
        match class() {
            Some(class) if class == Self::compound_marks().1 => Self::Msi,
            _ => Self::Unknown,
        }
    }

    fn zip(file: &File, names: &Names) -> Self {
        let app = |folder: &str| names.fits(&format!("{folder}*.app/Contents/Info.plist"));
        if let Some(about) = names.find("Payload/*.app/Info.plist") {
            // Both forms of the file have the name of the platform as it is.
            let tv = b"AppleTVOS";
            let about = about.content(file).unwrap_or_default();
            let is_tv = about.windows(tv.len()).any(|word| word == tv);
            return if is_tv { Self::TvApp } else { Self::Ipa };
        }
        match () {
            () if names.has("AppxManifest.xml") => Self::Msix,
            () if names.has("AppxMetadata/AppxBundleManifest.xml") => Self::MsixBundle,
            // An Android library has a manifest as well, and classes.jar.
            () if names.has("AndroidManifest.xml") && !names.has("classes.jar") => Self::Apk,
            () if names.fits("*.apk") || names.fits("splits/*.apk") => Self::ApkParts,
            () if app("") || app("*/") => Self::MacZip,
            () if names.has("META-INF/MANIFEST.MF") => Self::Jar,
            () => Self::archive(names.all()),
        }
    }

    /// An archive with these names in it, where a folder's ends in `/`.
    #[must_use]
    pub fn archive<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        match Holds::archive(names) {
            Holds::Nothing => Self::Unknown,
            holds => Self::Archive(holds),
        }
    }

    fn text(head: &[u8]) -> Self {
        let text = String::from_utf8_lossy(head);
        let first = text
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'));
        match first {
            Some("[Flatpak Ref]") => Self::FlatpakRef,
            _ => Self::Unknown,
        }
    }

    /// Where it opens, if anywhere.
    #[must_use]
    pub const fn system(self) -> Option<System> {
        match self {
            Self::Exe | Self::Msi | Self::Msix | Self::MsixBundle => Some(System::Windows),
            Self::Apk => Some(System::Android),
            Self::Ipa => Some(System::Ios),
            Self::TvApp => Some(System::Tvos),
            Self::MacZip | Self::Dmg | Self::Pkg => Some(System::Macos),
            Self::Deb => Some(System::Ubuntu),
            Self::Rpm => Some(System::Fedora),
            Self::Flatpak | Self::FlatpakRef => Some(System::Flatpak),
            Self::Disc(Holds::For(system)) | Self::Archive(Holds::For(system)) => Some(system),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
