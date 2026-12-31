//! The volumes file: the list of the volumes, which the host asks for.

use crate::Volume;

/// What is in the volumes file. A line is a volume's name, type, size in
/// bytes, device and the serial of the drive it is on, tab-separated. The name
/// is empty for one that could not be mounted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VolumeList {
    text: String,
}

impl VolumeList {
    /// The one that `text` is.
    #[must_use]
    pub fn read(text: String) -> Self {
        Self { text }
    }

    /// Adds `volume`, mounted as `name`.
    pub fn add(&mut self, name: &str, volume: &Volume, size: u64, serial: &str) {
        let Volume { fstype, device, .. } = volume;
        // The serial is the drive's own word.
        let serial: String = serial.chars().filter(char::is_ascii_graphic).collect();
        self.text
            .extend([name, "\t", fstype, "\t", &size.to_string()]);
        self.text.extend(["\t", device, "\t", &serial, "\n"]);
    }

    /// It as it is written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The names of those that are mounted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.text
            .lines()
            .filter_map(|line| line.split('\t').next())
            .filter(|name| !name.is_empty())
    }

    /// The type of the one on `device`, and its name if it is mounted.
    #[must_use]
    pub fn on(&self, device: &str) -> Option<(&str, Option<&str>)> {
        self.text.lines().find_map(|line| {
            let mut fields = line.split('\t');
            let (name, fstype) = (fields.next()?, fields.next()?);
            (fields.nth(1)? == device).then_some((fstype, Some(name).filter(|n| !n.is_empty())))
        })
    }

    /// The device that the one mounted as `name` is on.
    #[must_use]
    pub fn device_of(&self, name: &str) -> Option<&str> {
        self.text.lines().find_map(|line| {
            let mut fields = line.split('\t');
            fields.next().filter(|first| *first == name)?;
            fields.nth(2)
        })
    }
}
