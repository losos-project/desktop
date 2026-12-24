//! Which device is mounted where.
use std::path::PathBuf;

/// The text of `/proc/self/mountinfo`.
#[derive(Debug, Clone, Copy)]
pub struct Mounts<'a>(pub &'a str);

impl Mounts<'_> {
    /// The device mounted at `target`, the last one if several are.
    #[must_use]
    pub fn source(self, target: &str) -> Option<PathBuf> {
        self.0.lines().rev().find_map(|line| {
            let (mount, device) = line.split_once(" - ")?;
            (mount.split(' ').nth(4)? == target)
                .then(|| device.split(' ').nth(1).map(PathBuf::from))?
        })
    }
}
