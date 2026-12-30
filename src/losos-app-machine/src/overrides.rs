//! What the person, or who looks after the computer, changed of an app's
//! permissions.

use std::path::{Path, PathBuf};

use crate::names::AppId;
use crate::person::Person;

/// The folders Flatpak keeps the changes in. It prints an app's permissions
/// with them applied, where what was taken from an app looks like what the
/// app never asked for.
#[derive(Debug)]
pub struct Overrides([PathBuf; 3]);

impl Overrides {
    pub fn of(person: &Person) -> Self {
        Self([
            "/etc/flatpak/overrides".into(),
            "/var/lib/flatpak/overrides".into(),
            person.installation().join("overrides"),
        ])
    }

    /// Whether the graphics card was taken from `app`, or from every app.
    pub fn take_card(&self, app: &AppId) -> bool {
        let files = self.0.iter();
        let mut files = files.flat_map(|folder| ["global", app.as_str()].map(|f| folder.join(f)));
        files.any(|file| Self::takes_card(&file))
    }

    fn takes_card(file: &Path) -> bool {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let mut devices = text
            .lines()
            .filter_map(|line| line.strip_prefix("devices="));
        devices.any(|devices| devices.split(';').any(|device| device == "!dri"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_taken_from_one_app_or_from_all() {
        let folder = tempfile::tempdir().unwrap();
        let [first, second] = ["first", "second"].map(|name| folder.path().join(name));
        std::fs::create_dir(&second).unwrap();
        let overrides = Overrides([first.clone(), first, second.clone()]);
        let [gimp, other] = ["org.gimp.GIMP", "org.gnome.Loupe"].map(|a| AppId::parse(a).unwrap());
        assert!(!overrides.take_card(&gimp));
        std::fs::write(
            second.join("org.gimp.GIMP"),
            "[Context]\ndevices=!kvm;!dri;\n",
        )
        .unwrap();
        assert!(overrides.take_card(&gimp));
        assert!(!overrides.take_card(&other));
        std::fs::write(second.join("global"), "[Context]\ndevices=!dri;\n").unwrap();
        assert!(overrides.take_card(&other));
    }
}
