//! What each kind of package is called, by people and by programs.

use super::{Holds, Kind, Program, System};

impl Kind {
    /// What it is, to people.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Exe => "a Windows program",
            Self::Msi | Self::Msix | Self::MsixBundle => "a Windows installer",
            Self::Apk => "an Android app",
            Self::Ipa => "an app for iPhone or iPad",
            Self::TvApp => "an app for Apple TV",
            Self::MacZip => "a Mac app",
            Self::Dmg => "a Mac disk image",
            Self::Pkg => "a Mac installer",
            Self::Flatpak | Self::FlatpakRef => "a Flatpak app",
            Self::NotRun(Program::Library) => {
                "a part of a Windows program, which does not open by itself"
            }
            Self::NotRun(Program::OtherProcessor) => {
                "a Windows program for another kind of processor"
            }
            Self::NotRun(Program::NotForPeople) => "a driver or a program for a PC's firmware",
            Self::NotRun(_) => "a program for DOS or a 16-bit Windows, which Windows 11 can't run",
            Self::ApkParts => "an Android app in several parts, which can't be installed from here",
            Self::Deb => "a package for Debian or Ubuntu",
            Self::Rpm => "a package for Fedora or openSUSE",
            Self::AppImage => "an AppImage",
            Self::Snap => "a Snap package",
            Self::Jar => "a Java program",
            Self::LinuxProgram => "a program for Linux by itself",
            Self::Disc(Holds::WholeSystem) => {
                "a disc that installs a whole system, which needs a machine of its own"
            }
            Self::Disc(Holds::Nothing) => "a disc without a program for any system here",
            Self::Disc(Holds::For(System::Windows)) => "a disc with a Windows installer",
            Self::Disc(_) => "a disc with an installer",
            Self::Archive(Holds::For(System::Windows)) => "an archive with a Windows program",
            Self::Archive(Holds::For(System::Macos)) => "an archive with a Mac app",
            Self::Archive(_) => "an archive with a package",
            Self::Unknown => "not a package that LosOS knows",
        }
    }

    /// The endings that a guest opens such a file by. The first is added to
    /// a name that has none of them.
    #[must_use]
    pub const fn endings(self) -> &'static [&'static str] {
        match self {
            Self::Exe => &["exe"],
            Self::Msi => &["msi"],
            Self::Msix => &["msix", "appx"],
            Self::MsixBundle => &["msixbundle", "appxbundle"],
            Self::Apk => &["apk"],
            Self::Ipa | Self::TvApp => &["ipa"],
            Self::MacZip => &["zip"],
            Self::Dmg => &["dmg"],
            Self::Pkg => &["pkg", "mpkg"],
            Self::Flatpak => &["flatpak"],
            Self::FlatpakRef => &["flatpakref"],
            Self::Deb => &["deb"],
            Self::Rpm => &["rpm"],
            Self::Disc(_) => &["iso", "img"],
            _ => &[],
        }
    }

    /// The media type that `losos-packages type` says. A Mac app in a zip and
    /// an Android app in parts have none of their own but these.
    #[must_use]
    pub const fn media_type(self) -> Option<&'static str> {
        Some(match self {
            Self::Exe | Self::NotRun(_) => "application/vnd.microsoft.portable-executable",
            Self::Msi => "application/x-msi",
            Self::Msix => "application/msix",
            Self::MsixBundle => "application/msixbundle",
            Self::Apk => "application/vnd.android.package-archive",
            Self::ApkParts => "application/vnd.losos.android-parts+zip",
            Self::Ipa | Self::TvApp => "application/x-ios-app",
            Self::MacZip => "application/vnd.losos.mac-app+zip",
            Self::Dmg => "application/x-apple-diskimage",
            Self::Pkg => "application/x-xar",
            Self::Flatpak => "application/vnd.flatpak",
            Self::FlatpakRef => "application/vnd.flatpak.ref",
            Self::Deb => "application/vnd.debian.binary-package",
            Self::Rpm => "application/x-rpm",
            Self::AppImage => "application/vnd.appimage",
            Self::Snap => "application/vnd.snap",
            Self::Disc(Holds::For(_)) => "application/vnd.losos.package-disc",
            Self::Archive(_) => "application/vnd.losos.package-archive",
            // What `.iso` is called: it opens as a folder.
            Self::Disc(_) => "application/vnd.efi.iso",
            Self::Jar | Self::LinuxProgram | Self::Unknown => return None,
        })
    }
}
