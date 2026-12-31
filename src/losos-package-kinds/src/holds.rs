//! What a disc or an archive has for a system, told from the names in it.

use crate::system::System;

/// The system that what is inside is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Holds {
    /// Packages for one that opens them here.
    For(System),
    /// A whole system, to start a PC with.
    WholeSystem,
    Nothing,
}

impl Holds {
    /// How deep in folders an installer is looked for: one inside another
    /// folder, as archives often have.
    #[must_use]
    pub const fn depth() -> usize {
        2
    }

    /// The endings of packages, with the system for each. An archive that has
    /// several is for the first: what runs here with the least around it.
    const fn endings() -> [(&'static str, System); 13] {
        [
            (".flatpak", System::Flatpak),
            (".flatpakref", System::Flatpak),
            (".deb", System::Ubuntu),
            (".rpm", System::Fedora),
            (".apk", System::Android),
            (".ipa", System::Ios),
            (".exe", System::Windows),
            (".msi", System::Windows),
            (".msix", System::Windows),
            (".app/", System::Macos),
            (".pkg", System::Macos),
            (".mpkg", System::Macos),
            (".dmg", System::Macos),
        ]
    }

    /// Told from an archive's names, where a folder's ends in `/`.
    #[must_use]
    pub fn archive<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let near: Vec<String> = names
            .into_iter()
            .map(|name| name.trim_start_matches("./"))
            .filter_map(Self::near)
            .collect();
        let mut endings = Self::endings().into_iter();
        let found = endings.find(|(ending, _)| near.iter().any(|name| name.ends_with(ending)));
        found.map_or(Self::Nothing, |(_, system)| Self::For(system))
    }

    /// Told from a disc's names. Windows' own installer is a program too, but
    /// one for a PC that starts from the disc.
    #[must_use]
    pub fn disc(names: &[String]) -> Self {
        let has = |wanted: &str| names.iter().any(|name| name.eq_ignore_ascii_case(wanted));
        let starts = ["efi/", "bootmgr", "isolinux/", "casper/", "images/pxeboot/"];
        if starts.into_iter().any(has) {
            return Self::WholeSystem;
        }
        if has("autorun.inf") {
            return Self::For(System::Windows);
        }
        Self::archive(names.iter().map(String::as_str))
    }

    /// The name in small letters, up to the app or the depth it may be at.
    fn near(name: &str) -> Option<String> {
        let name = name.to_lowercase();
        if let Some(end) = name.find(".app/") {
            let app = &name[..end + 5];
            return (app.split('/').count() <= Self::depth() + 1).then(|| app.to_owned());
        }
        (name.split('/').count() <= Self::depth()).then_some(name)
    }
}

#[cfg(test)]
mod tests;
