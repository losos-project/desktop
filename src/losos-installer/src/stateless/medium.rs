//! What the medium carries for LosOS's layout, as installer-stateless.nix
//! writes it, and what this machine is.
//!
//! The systems and disko scripts are built ahead, so nothing is evaluated
//! or downloaded at install time. A disko script names its drives, which
//! only the person at the keyboard knows, so each is built for drives at
//! fixed names under [`Medium::links`] that the install points at the
//! drives picked. A system differs by firmware and unlock only, so one is
//! built for each of those, and a script for each system and drive count.
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// Where the installer's live system keeps the manifest (stateless.nix).
pub const MANIFEST: &str = "/etc/losos-installer/stateless.json";

/// The manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Medium {
    /// The architecture the systems are for, as the kernel names it.
    pub arch: String,
    /// The PATH every command runs with: nixos-install, nix, git and the rest.
    pub path: String,
    /// The OS's flake, which the installed system rebuilds from.
    pub source: PathBuf,
    /// The store registration of everything below, which `nix-store
    /// --load-db` reads so nixos-install can copy from the medium's store.
    pub registration: PathBuf,
    /// Where disko mounts the new root.
    pub mount: PathBuf,
    /// The persistent volume's mount point inside the new root, relative.
    pub persist: String,
    /// The key file the disko scripts format with.
    pub keyfile: PathBuf,
    /// The logical volume that holds the LUKS header, for the TPM2 token.
    pub luks: PathBuf,
    /// The directory of the disko scripts' fixed drive names.
    pub links: PathBuf,
    /// The installed systems.
    pub systems: Vec<Built>,
    /// The disko scripts.
    pub disko: Vec<Script>,
}

/// One installed system's closure.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Built {
    /// Built for a legacy BIOS start.
    pub bios: bool,
    /// Built to open /persist with a TPM2 token rather than the key file.
    pub tpm: bool,
    /// Its toplevel.
    pub path: PathBuf,
}

/// One disko script.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Script {
    /// How many drives it lays out.
    pub drives: usize,
    /// With a BIOS boot partition.
    pub bios: bool,
    /// For the system that opens /persist with a TPM2 token.
    pub tpm: bool,
    /// The script.
    pub path: PathBuf,
}

/// What this machine is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    /// Started by a legacy BIOS: `x86_64` with no EFI in sysfs.
    pub bios: bool,
    /// A TPM2 is visible.
    pub chip: bool,
}

impl Facts {
    /// Read from `sys` and `dev` (`/sys`, `/dev`) for `arch`.
    #[must_use]
    pub fn read(arch: &str, sys: &Path, dev: &Path) -> Facts {
        Facts {
            bios: arch == "x86_64" && !sys.join("firmware/efi").exists(),
            chip: dev.join("tpmrm0").exists() || dev.join("tpm0").exists(),
        }
    }
}

impl Medium {
    /// The manifest at `path`, or `None` where there is none: the medium
    /// installs the image.
    ///
    /// # Errors
    /// When it is there and cannot be read.
    #[must_use]
    pub fn read(path: &Path) -> Option<Result<Medium, String>> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => return Some(Err(format!("{}: {e}", path.display()))),
        };
        Some(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display())))
    }

    /// The closure for this firmware and unlock.
    ///
    /// # Errors
    /// When the medium carries none.
    pub fn system(&self, bios: bool, tpm: bool) -> Result<&Path, String> {
        self.systems
            .iter()
            .find(|s| s.bios == bios && s.tpm == tpm)
            .map(|s| s.path.as_path())
            .ok_or_else(|| {
                let firmware = if bios { "a legacy BIOS" } else { "UEFI" };
                let unlock = if tpm { "a TPM" } else { "a key file" };
                format!("This medium carries no system for {firmware} with {unlock}.")
            })
    }

    /// The disko script for this many drives, this firmware and unlock.
    ///
    /// # Errors
    /// When the medium carries none, as for more drives than it was built for.
    pub fn disko(&self, drives: usize, bios: bool, tpm: bool) -> Result<&Path, String> {
        self.disko
            .iter()
            .find(|s| s.drives == drives && s.bios == bios && s.tpm == tpm)
            .map(|s| s.path.as_path())
            .ok_or_else(|| format!("This medium cannot lay out {drives} drives."))
    }

    /// The fixed name the disko scripts give drive `index`.
    #[must_use]
    pub fn link(&self, index: usize) -> PathBuf {
        self.links.join(format!("drive{index}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_installer_stateless_nix_writes() {
        let dir = std::env::temp_dir().join(format!("losos-manifest-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("stateless.json");
        assert!(Medium::read(&path).is_none(), "no manifest: the image");
        fs::write(&path, r#"{"arch":"x86_64","disko":[{"bios":false,"drives":1,"path":"/nix/store/d","tpm":true}],
          "keyfile":"/etc/keys/persist-keyfile","links":"/dev/losos-install","luks":"/dev/persist-vg/persist",
          "mount":"/mnt","path":"/nix/store/b/bin","persist":"persist","registration":"/nix/store/r/registration",
          "source":"/nix/store/s","systems":[{"bios":false,"path":"/nix/store/t","tpm":true}]}"#).unwrap();
        let medium = Medium::read(&path).unwrap().unwrap();
        assert_eq!(
            medium.system(false, true).unwrap(),
            Path::new("/nix/store/t")
        );
        assert!(medium.system(false, false).is_err());
        assert_eq!(
            medium.disko(1, false, true).unwrap(),
            Path::new("/nix/store/d")
        );
        assert_eq!(medium.link(0), Path::new("/dev/losos-install/drive0"));
        fs::write(&path, "{").unwrap();
        assert!(Medium::read(&path).unwrap().is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
