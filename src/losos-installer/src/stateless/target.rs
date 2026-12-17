//! The machine's own settings, `install-target.nix`, which the installed
//! system's flake reads from `/etc/nixos` by an impure evaluation
//! (nixos/modules/install-target.nix): without them a rebuild would forget
//! the drives, the firmware and the unlock.
use std::fs;
use std::path::{Path, PathBuf};

/// The file's name inside the flake.
pub const FILE: &str = "install-target.nix";

/// `disk` by a name that survives a reboot: its `/dev/disk/by-id` link in
/// `by_id`, or `disk` itself where it has none. A model-and-serial name is
/// preferred to a `wwn-` or `nvme-eui.` one, which say nothing to a person.
#[must_use]
pub fn stable_path(disk: &Path, by_id: &Path) -> PathBuf {
    let Ok(wanted) = fs::canonicalize(disk) else {
        return disk.to_path_buf();
    };
    let mut names: Vec<PathBuf> = fs::read_dir(by_id)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| fs::canonicalize(p).is_ok_and(|t| t == wanted))
        .collect();
    names.sort_by_key(|p| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        (
            name.starts_with("wwn-") || name.starts_with("nvme-eui."),
            name.into_owned(),
        )
    });
    names
        .into_iter()
        .next()
        .unwrap_or_else(|| disk.to_path_buf())
}

/// A Nix string literal.
fn nix_string(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace("${", "\\${");
    format!("\"{escaped}\"")
}

/// The file's text: the switch on, the drives, the firmware and the unlock,
/// and an assertion that the machine is the architecture it was installed
/// as, so a rebuild of the other architecture's system stops at evaluation.
#[must_use]
pub fn render(arch: &str, drives: &[PathBuf], bios: bool, tpm: bool) -> String {
    let drives: Vec<String> = drives
        .iter()
        .map(|d| nix_string(&d.to_string_lossy()))
        .collect();
    let arch = nix_string(arch);
    format!(
        "# This machine's settings, written by the installer\n\
         # (nixos/modules/install-target.nix).\n\
         {{ pkgs, ... }}:\n\
         {{\n\
         \x20 assertions = [\n\
         \x20   {{\n\
         \x20     assertion = pkgs.stdenv.hostPlatform.parsed.cpu.name == {arch};\n\
         \x20     message = \"This machine was installed as \" + {arch} + \".\";\n\
         \x20   }}\n\
         \x20 ];\n\
         \x20 losos.storage = {{\n\
         \x20   stateless = true;\n\
         \x20   drives = [ {drives} ];\n\
         \x20   bios = {bios};\n\
         \x20   tpm = {tpm};\n\
         \x20 }};\n\
         }}\n",
        drives = drives.join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_the_settings() {
        let text = render(
            "x86_64",
            &[PathBuf::from("/dev/disk/by-id/ata-X")],
            true,
            false,
        );
        assert!(text.contains("drives = [ \"/dev/disk/by-id/ata-X\" ];"));
        assert!(text.contains("bios = true;"));
        assert!(text.contains("tpm = false;"));
        assert!(text.contains("stateless = true;"));
        assert!(text.contains("parsed.cpu.name == \"x86_64\""));
    }

    #[test]
    fn quotes_what_nix_would_read() {
        assert_eq!(nix_string("a\"b${c}\\"), "\"a\\\"b\\${c}\\\\\"");
    }

    #[test]
    fn prefers_a_named_link() {
        let dir = std::env::temp_dir().join(format!("losos-by-id-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("by-id")).unwrap();
        let disk = dir.join("sda");
        fs::write(&disk, "").unwrap();
        std::os::unix::fs::symlink(&disk, dir.join("by-id/wwn-0x1")).unwrap();
        std::os::unix::fs::symlink(&disk, dir.join("by-id/ata-Disk_1")).unwrap();
        assert_eq!(
            stable_path(&disk, &dir.join("by-id")),
            dir.join("by-id/ata-Disk_1")
        );
        let other = dir.join("sdb");
        fs::write(&other, "").unwrap();
        assert_eq!(stable_path(&other, &dir.join("by-id")), other);
        let _ = fs::remove_dir_all(&dir);
    }
}
