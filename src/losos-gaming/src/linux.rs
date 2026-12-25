//! The Linux flavour of the gaming machine: Ubuntu, provisioned by
//! cloud-init into a PC that meets Easy Anti-Cheat Linux v2's
//! requirements, so Epic's launcher can start Fortnite in it
//! (docs/games-machine.md, "The Fortnite machine").
//!
//! Epic checks how the system booted, not what it is: a kernel signed
//! with a key on Epic's well-known list, Secure Boot with such keys, a
//! TPM 2.0 with the boot measured into it, the IOMMU on with passthrough
//! off, lockdown in integrity mode, kexec off and the BPF security module
//! loaded. NixOS and the host's own kernel are signed with LosOS's key,
//! which is not on the list, so the machine runs Ubuntu, whose kernel,
//! shim and GRUB Canonical signs and Epic lists, under the same Secure
//! Boot firmware, TPM and graphics card the Windows machine has.

use std::path::Path;
use std::process::Command;

use miette::{bail, IntoDiagnostic, WrapErr};

/// Ubuntu 26.04 LTS's cloud image, pinned to a dated release: `release/`
/// would make every machine a different one. Canonical's own SHA256SUMS
/// for that release names the hash.
pub const IMAGE_URL: &str = "https://cloud-images.ubuntu.com/releases/26.04/release-20261129/ubuntu-26.04-server-cloudimg-amd64.img";
pub const IMAGE_SHA256: &str = "28e6cfe70a195c262710462f8047639f7948b48adcb4a3f1417fe1a53850ab6d";
/// Epic's own download of the launcher for Debian and Ubuntu. It is not
/// pinned: Epic replaces it with each build, and the launcher updates
/// itself anyway.
pub const EPIC_DEB: &str = "https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/installer/download/EpicGamesLauncher-x86_64.deb";

/// The volume the downloaded image is uploaded into: the machine's disk.
pub use crate::domain::DISK;
/// The provisioning CD's volume, named as `losos-gaming ready` looks for
/// the CDs a machine was made with.
pub const SEED_VOLUME: &str = "losos-gaming-cd0.iso";

/// What cloud-init runs once, at the machine's first boot.
#[must_use]
pub fn user_data() -> String {
    include_str!("../provision/ubuntu.sh").replace("@EPIC_DEB@", EPIC_DEB)
}

/// cloud-init's identity for the machine. The instance ID is what makes
/// its user data run once: a new one would run it again.
#[must_use]
pub fn meta_data() -> String {
    "instance-id: losos-gaming-1\nlocal-hostname: gaming\n".to_owned()
}

/// Downloads the image into `dir`, checks it against the pinned hash and
/// returns its path. Nothing in it is read as anything but bytes.
///
/// # Errors
/// If it cannot be downloaded, or is not the image that is pinned.
pub fn fetch_image(dir: &Path) -> miette::Result<std::path::PathBuf> {
    let path = dir.join("ubuntu.img");
    tracing::info!(url = IMAGE_URL, "downloading Ubuntu's cloud image");
    let status = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", "=https", "--tlsv1.2", "--output"])
        .arg(&path)
        .arg(IMAGE_URL)
        .status()
        .into_diagnostic()
        .wrap_err("cannot run curl")?;
    if !status.success() {
        bail!("cannot download {IMAGE_URL}");
    }
    let out = Command::new("sha256sum")
        .arg(&path)
        .output()
        .into_diagnostic()
        .wrap_err("cannot run sha256sum")?;
    let sum = String::from_utf8_lossy(&out.stdout);
    if sum.split_whitespace().next() != Some(IMAGE_SHA256) {
        bail!(
            "the downloaded image is not the release this program pins ({IMAGE_SHA256}); got {sum}"
        );
    }
    Ok(path)
}

/// The CD cloud-init reads, labelled `cidata`, made from user-data and
/// meta-data in `dir`.
///
/// # Errors
/// If a file cannot be written, or xorriso cannot make the CD.
pub fn seed_iso(dir: &Path) -> miette::Result<std::path::PathBuf> {
    let tree = dir.join("seed");
    std::fs::create_dir_all(&tree).into_diagnostic()?;
    std::fs::write(tree.join("user-data"), user_data()).into_diagnostic()?;
    std::fs::write(tree.join("meta-data"), meta_data()).into_diagnostic()?;
    let iso = dir.join("seed.iso");
    let status = Command::new("xorriso")
        .args(["-as", "mkisofs", "-quiet", "-J", "-R", "-V", "cidata", "-o"])
        .arg(&iso)
        .arg(&tree)
        .status()
        .into_diagnostic()
        .wrap_err("cannot run xorriso")?;
    if !status.success() {
        bail!("xorriso could not make the provisioning CD");
    }
    Ok(iso)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_is_set_up_for_the_anti_cheats_requirements() {
        let script = user_data();
        for wanted in [
            // Boot options Epic's player guide has Ubuntu add.
            "lockdown=integrity",
            "intel_iommu=on",
            "iommu.passthrough=0",
            "sysctl.kernel.kexec_load_disabled=1",
            ",bpf",
            "update-grub",
            // Canonical's signed kernel, and signed NVIDIA modules.
            "linux-image-generic",
            "ubuntu-drivers install",
            // Epic's launcher, from Epic.
            EPIC_DEB,
            "apt-get install -y /tmp/epic-games-launcher.deb",
            // Its sign-in's keyring, and the session it draws in.
            "gnome-keyring-daemon",
            "exec EpicGamesLauncher",
            "exec dbus-run-session -- sway",
        ] {
            assert!(script.contains(wanted), "{wanted} missing:\n{script}");
        }
        assert!(!script.contains("@EPIC_DEB@"));
        assert!(script.starts_with("#!/bin/bash\n"));
    }

    #[test]
    fn the_machine_powers_off_when_it_is_provisioned() {
        let script = user_data();
        assert!(script.trim_end().ends_with("poweroff"));
    }

    #[test]
    fn the_image_is_pinned_to_a_dated_release_and_a_hash() {
        assert!(IMAGE_URL.contains("/release-2026"));
        assert_eq!(IMAGE_SHA256.len(), 64);
    }
}
