//! Flathub's catalogue in the new system's root, so that the Store is full
//! the first time it opens, with a network or without. `FlatPark`'s is left
//! for the installed system: the install must not wait on flatpark.org.
//!
//! The new system fetches it, with its own Flatpak and the key it pins
//! (nixos/modules/flathub-seed.nix): the medium has no room for Flatpak and
//! what it needs. The files wait in memory until root is made, which is
//! when repart copies them in, also where root is encrypted.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::confined::Confined;
use crate::encrypt::Layout;
use crate::install::{Event, command};
use crate::serve::Config;

/// The step that fetches the catalogue. An install goes on without it: the
/// installed system fetches it too, once it has a network.
#[derive(Debug, Clone)]
pub struct Catalogue {
    /// What root, /home and swap are made from.
    layout: Layout,
}

impl Catalogue {
    /// Where the new system's program leaves the catalogue, and what that is
    /// renamed to once whole.
    const STATE: &'static str = "var/lib/flatpak";
    const WHOLE: &'static str = "whole";
    /// The GPT type of `/usr` on x86-64, and the label of an empty slot.
    const USR: &'static str = "8484680c-9521-48c6-9c11-b0720656f69e";
    const EMPTY: &'static str = "_empty";

    /// `None` when the medium leaves root to the first boot whatever it
    /// installs, and there is nowhere to put a catalogue.
    #[must_use]
    pub fn of(config: &Config) -> Option<Self> {
        let layout = config.encryption.clone()?;
        Some(Self { layout })
    }

    /// Fetches the catalogue with the system just written to `disk`.
    /// [`Layout::make`] then copies it into root, which happens here when
    /// no later step makes root (`alone`).
    pub(crate) fn seed(&self, disk: &str, work: &Path, alone: bool, events: &Sender<Event>) {
        let line = |text: String| {
            let _ = events.send(Event::Line(text));
        };
        if let Err(e) = Self::fetch(disk, work, events) {
            Self::clear(work, events);
            line(format!(
                "The new system fetches Flathub's catalogue itself, once it is online: {e}"
            ));
        } else if alone {
            // Without root, the first boot makes it, as it always could.
            if let Err(e) = self.layout.make(disk, work, true, events) {
                line(format!("The first start makes root, /home and swap: {e}"));
            }
            Self::clear(work, events);
        }
    }

    /// Has the root repart makes from the definitions in `more` start with
    /// the catalogue, and says whether there is one.
    pub(crate) fn add(more: &Path, work: &Path) -> std::io::Result<bool> {
        let whole = Self::root(work).join(Self::WHOLE);
        if !whole.is_dir() {
            return Ok(false);
        }
        let drop_in = Self::drop_in(more);
        if let Some(dir) = drop_in.parent() {
            fs::create_dir_all(dir)?;
        }
        let copy = format!("CopyFiles={}:/{}", whole.display(), Self::STATE);
        fs::write(drop_in, format!("[Partition]\n{copy}\n"))?;
        Ok(true)
    }

    /// Undoes [`Self::add`], and lets go of the catalogue.
    pub(crate) fn leave_out(more: &Path, work: &Path, events: &Sender<Event>) {
        let _ = fs::remove_file(Self::drop_in(more));
        Self::clear(work, events);
    }

    /// Stops the program when an installer that crashed left it running, and
    /// frees the memory the catalogue took.
    pub(crate) fn clear(work: &Path, events: &Sender<Event>) {
        let root = Self::root(work);
        if root.join("usr").exists() {
            Confined::stop(events);
            let _ = command("umount", &["-R", &root.to_string_lossy()], false, events);
        }
    }

    fn drop_in(more: &Path) -> PathBuf {
        more.join("30-root.conf.d/flathub.conf")
    }

    /// The root the program sees, in memory.
    fn root(work: &Path) -> PathBuf {
        work.join("flathub")
    }

    fn fetch(disk: &str, work: &Path, events: &Sender<Event>) -> Result<(), String> {
        Self::clear(work, events);
        let root = Self::root(work);
        let failed = |e: std::io::Error| format!("{}: {e}", root.display());
        let run = |program: &str, args: &[&str]| command(program, args, false, events);
        run("udevadm", &["settle"])?;
        let columns = "PATH,PARTTYPE,PARTLABEL";
        let args = ["--raw", "--noheadings", "--output", columns, disk];
        let node = Self::written(&command("lsblk", &args, true, events)?)
            .ok_or_else(|| format!("{disk} has no system on it"))?;

        fs::create_dir_all(&root).map_err(failed)?;
        let path = root.to_string_lossy();
        // More than the 130 MB it takes, since ostree wants 500 MB free.
        let tmpfs = ["-t", "tmpfs", "-o", "size=1G,mode=0755", "flathub", &path];
        run("mount", &tmpfs)?;
        let usr = root.join("usr");
        fs::create_dir(&usr).map_err(failed)?;
        run("mount", &["-o", "ro", &node, &usr.to_string_lossy()])?;
        Confined { root: &root }.run(events)?;
        run("umount", &[&usr.to_string_lossy()])?;
        fs::rename(root.join(Self::STATE), root.join(Self::WHOLE)).map_err(failed)
    }

    /// The node of the `/usr` slot with a system in it, from lsblk's list of
    /// nodes, types and labels.
    fn written(listing: &str) -> Option<String> {
        listing.lines().find_map(|line| {
            let mut fields = line.split(' ');
            let (node, kind, label) = (fields.next()?, fields.next()?, fields.next()?);
            (kind == Self::USR && label != Self::EMPTY).then(|| node.to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slot_with_a_system_is_found() {
        let listing = "/dev/vda  \n\
            /dev/vda1 c12a7328-f81f-11d2-ba4b-00a0c93ec93b esp\n\
            /dev/vda3 77ff5f63-e7b6-4633-acf4-1565b864c0e6 losos-desktop_1\n\
            /dev/vda4 8484680c-9521-48c6-9c11-b0720656f69e _empty\n\
            /dev/vda6 8484680c-9521-48c6-9c11-b0720656f69e losos-desktop_1\n";
        assert_eq!(Catalogue::written(listing).as_deref(), Some("/dev/vda6"));
        assert_eq!(Catalogue::written("/dev/vda  \n"), None);
    }

    #[test]
    fn root_gets_only_a_catalogue_that_was_fetched() {
        let dir = std::env::temp_dir().join(format!("losos-catalogue-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let more = dir.join("repart.d");
        let conf = more.join("30-root.conf.d/flathub.conf");
        fs::create_dir_all(&more).unwrap();
        // One that was cut short is still where Flatpak writes it.
        fs::create_dir_all(dir.join("flathub/var/lib/flatpak")).unwrap();
        assert!(!Catalogue::add(&more, &dir).unwrap());
        assert!(!conf.exists());

        let whole = dir.join("flathub/whole");
        fs::create_dir_all(&whole).unwrap();
        assert!(Catalogue::add(&more, &dir).unwrap());
        assert_eq!(
            fs::read_to_string(&conf).unwrap(),
            format!(
                "[Partition]\nCopyFiles={}:/var/lib/flatpak\n",
                whole.display()
            )
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        Catalogue::leave_out(&more, &dir, &tx);
        assert!(!conf.exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
