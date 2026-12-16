//! The install's options for common's planner: the drives picked, the
//! medium's prebuilt pieces and this machine's facts.
use std::path::{Path, PathBuf};

use losos_install_core::{
    Config, Drives, Format, Options, Paths, System, Target, Unlock, UnlockKind, Until,
};

use crate::stateless::medium::{Facts, Medium};
use crate::stateless::target;

/// The installer's own steps, before disko runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extra {
    /// Register the medium's store paths (`nix-store --load-db` of this
    /// file), so `nixos-install --system` copies the closure from the
    /// medium's store instead of looking for it online.
    LoadStore(PathBuf),
    /// Make the directory (first) of the disko scripts' fixed drive names,
    /// `drive0` and on, links to these drives in order.
    LinkDrives(PathBuf, Vec<PathBuf>),
}

/// The options of an install onto `drives` (by a stable path) with `unlock`,
/// the flake copied into `work`.
///
/// # Errors
/// When the medium carries no system or disko script for this machine.
pub fn options(
    medium: &Medium,
    drives: &[PathBuf],
    unlock: Unlock,
    facts: Facts,
    work: &Path,
) -> Result<Options<Extra>, String> {
    let tpm = unlock.kind() == UnlockKind::Tpm;
    let system = medium.system(facts.bios, tpm)?.to_path_buf();
    let script = medium.disko(drives.len(), facts.bios, tpm)?.to_path_buf();
    Ok(Options {
        drives: Drives::Named(drives.iter().map(|d| d.display().to_string()).collect()),
        unlock,
        paths: Paths::impermanent(
            &medium.mount,
            &medium.persist,
            &medium.keyfile,
            &medium.luks,
        ),
        config: Some(Config::Copy(medium.source.clone())),
        work: work.to_path_buf(),
        target: Some(Target {
            path: PathBuf::from(target::FILE),
            text: target::render(&medium.arch, drives, facts.bios, tpm),
        }),
        format: Format::Script(script),
        system: System::Closure(system),
        until: Until::Installed,
        persist_secrets: Vec::new(),
        before_format: vec![
            Extra::LoadStore(medium.registration.clone()),
            Extra::LinkDrives(medium.links.clone(), drives.to_vec()),
        ],
        after_install: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stateless::medium::{Built, Script};
    use losos_install_core::{Lsblk, Step};

    fn medium() -> Medium {
        let built = |bios, tpm| Built {
            bios,
            tpm,
            path: PathBuf::from(format!("/nix/store/system-{bios}-{tpm}")),
        };
        Medium {
            arch: "x86_64".into(),
            path: "/nix/store/tools/bin".into(),
            source: "/nix/store/source".into(),
            registration: "/nix/store/info/registration".into(),
            mount: "/mnt".into(),
            persist: "persist".into(),
            keyfile: "/etc/keys/persist-keyfile".into(),
            luks: "/dev/persist-vg/persist".into(),
            links: "/dev/losos-install".into(),
            systems: vec![built(false, true), built(false, false), built(true, true)],
            disko: [true, false]
                .map(|tpm| Script {
                    drives: 1,
                    bios: false,
                    tpm,
                    path: format!("/nix/store/disko-1-{tpm}").into(),
                })
                .into(),
        }
    }

    fn plan(unlock: Unlock) -> Vec<Step<Extra>> {
        let facts = Facts {
            bios: false,
            chip: true,
        };
        let drives = [PathBuf::from("/dev/disk/by-id/nvme-A")];
        let options = options(&medium(), &drives, unlock, facts, Path::new("/run/w")).unwrap();
        options
            .plan(&Lsblk {
                blockdevices: Vec::new(),
            })
            .unwrap()
            .0
    }

    #[test]
    fn links_the_drives_before_disko_and_installs_the_closure() {
        let steps = plan(Unlock::Tpm);
        let at = |f: &dyn Fn(&Step<Extra>) -> bool| steps.iter().position(f).unwrap();
        let link = at(&|s| matches!(s, Step::Custom(Extra::LinkDrives(..))));
        let load = at(&|s| matches!(s, Step::Custom(Extra::LoadStore(_))));
        let disko = at(&|s| matches!(s, Step::Format(..)));
        let enrol = at(&|s| matches!(s, Step::EnrollTpm(..)));
        let install = at(&|s| matches!(s, Step::Install(..)));
        assert!(load < disko && link < disko && enrol == disko + 1 && enrol < install);
        assert_eq!(
            steps[disko],
            Step::Format(
                Format::Script("/nix/store/disko-1-true".into()),
                "/run/w".into()
            )
        );
        assert!(steps.contains(&Step::Install(
            System::Closure("/nix/store/system-false-true".into()),
            "/run/w".into(),
            "/mnt".into()
        )));
        assert!(steps.contains(&Step::LayConfig(
            "/run/w".into(),
            "/mnt/persist/etc/nixos".into()
        )));
        let target = steps.iter().find_map(|s| match s {
            Step::WriteFile(p, t) => Some((p.clone(), t.clone())),
            _ => None,
        });
        let (path, text) = target.unwrap();
        assert_eq!(path, PathBuf::from("/run/w/install-target.nix"));
        assert!(text.contains("tpm = true;"));
    }

    #[test]
    fn key_file_unlock_takes_the_key_file_system() {
        let steps = plan(Unlock::Keyfile);
        assert!(steps.contains(&Step::Install(
            System::Closure("/nix/store/system-false-false".into()),
            "/run/w".into(),
            "/mnt".into()
        )));
        assert!(!steps.iter().any(|s| matches!(s, Step::EnrollTpm(..))));
    }

    #[test]
    fn refuses_what_the_medium_does_not_carry() {
        let facts = Facts {
            bios: true,
            chip: false,
        };
        let two = [PathBuf::from("/dev/a"), PathBuf::from("/dev/b")];
        let w = Path::new("/w");
        assert!(options(&medium(), &two[..1], Unlock::Keyfile, facts, w).is_err());
        let facts = Facts {
            bios: false,
            chip: true,
        };
        assert!(options(&medium(), &two, Unlock::Tpm, facts, w).is_err());
    }
}
