//! The free space a guest needs, all of it in the person's home: Podman's
//! images, the guest's installer and its disk. The home's own file system
//! tells the truth about it: homed allocates the whole image the home is in
//! as it opens it, so /home cannot run out underneath.

use std::path::Path;

use losos_words::t;

use crate::{guest::Guest, places::Places, tool::Tool};

/// Bytes free where a guest keeps its disk.
#[derive(Clone, Copy, Debug)]
pub struct Room(u64);

impl Room {
    const GIGABYTE: u64 = 1_000_000_000;

    /// Podman and QEMU give up a little before the last byte is taken.
    const NONE: u64 = 100_000_000;

    /// The room for `guest`, when `df` can tell.
    pub fn of(guest: Guest) -> Option<Self> {
        Self::at(&Places::of(guest).data())
    }

    fn at(folder: &Path) -> Option<Self> {
        let df = ["--output=avail", "--block-size=1", "--"].map(AsRef::as_ref);
        let args = df.into_iter().chain([folder.as_os_str()]);
        let table = Tool::new("df", args).read()?;
        table.lines().nth(1)?.trim().parse().ok().map(Self)
    }

    /// Whether the disk is as good as full.
    pub const fn is_gone(self) -> bool {
        self.0 < Self::NONE
    }

    /// Lets a setup go on that has the room, or whose guest has a disk here
    /// already. Otherwise leaves the reason for the app to show.
    pub fn check(guest: Guest) -> Result<(), String> {
        let places = Places::of(guest);
        if places.disk() > 0 {
            return Ok(());
        }
        match Self::of(guest).and_then(|room| room.lacking(guest)) {
            None => Ok(()),
            Some(why) => {
                places.give_up(&why);
                Err(why)
            }
        }
    }

    /// Why a new `guest` does not fit, when it does not.
    fn lacking(self, guest: Guest) -> Option<String> {
        let needed = guest.gigabytes();
        (self.0 < needed * Self::GIGABYTE).then(|| {
            // Rounded down, so that it never reads as what is needed.
            let tenths = self.0 / (Self::GIGABYTE / 10);
            t!(
                "%{name} needs %{needed} GB of free space to set itself up, and there is %{free} GB.",
                name = guest.name(),
                needed,
                free = format!("{}.{}", tenths / 10, tenths % 10)
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_that_does_not_fit_is_told_so() {
        let lacking = |bytes, guest| Room(bytes).lacking(guest);
        assert_eq!(lacking(30_000_000_000, Guest::Windows), None);
        assert_eq!(
            lacking(29_999_999_999, Guest::Windows).as_deref(),
            Some("Windows needs 30 GB of free space to set itself up, and there is 29.9 GB.")
        );
        assert_eq!(
            lacking(400_000_000, Guest::Macos).as_deref(),
            Some("macOS needs 35 GB of free space to set itself up, and there is 0.4 GB.")
        );
    }

    #[test]
    fn asks_df() {
        assert!(Room::at(Path::new("/")).is_some());
        assert!(Room::at(Path::new("/no/such/folder")).is_none());
        assert!(Room(0).is_gone() && !Room(Room::GIGABYTE).is_gone());
    }
}
