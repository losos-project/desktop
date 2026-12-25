//! What the backups leave out.

use std::{fs, path::Path};

use super::Options;

/// Paths under the home that are never backed up, relative to it: caches,
/// the trash, what Flatpak, containers and machines download or build, and
/// systemd-homed's copy of the account record with its password hashes.
pub const EXCLUDED: &[&str] = &[
    ".cache",
    ".config/losos-backup",
    ".local/state/losos-backup",
    ".local/share/Trash",
    ".local/share/flatpak",
    ".local/share/containers",
    ".local/share/libvirt",
    ".local/share/gnome-boxes",
    ".cargo/registry",
    ".cargo/git",
    ".rustup",
    ".npm",
    ".gradle/caches",
    ".m2/repository",
    ".nix-defexpr",
    ".identity",
];

/// The extra exclusions in `file`: one path per line, relative to the
/// home, `#` starting a comment.
pub fn read_excluded(file: &Path) -> Vec<String> {
    fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .map(|l| l.trim_start_matches("~/").trim_matches('/'))
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `rel` is left out by the list or by its own name.
pub(super) fn excluded(rel: &str, options: &Options) -> bool {
    let under = |prefix: &str| rel == prefix || rel.starts_with(&format!("{prefix}/"));
    if EXCLUDED.iter().any(|p| under(p)) || options.excluded.iter().any(|p| under(p)) {
        return true;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    // Each Flatpak app's own cache.
    if matches!(parts.as_slice(), [".var", "app", _, "cache", ..]) {
        return true;
    }
    parts.last() == Some(&"node_modules")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_persons_own_exclusions() {
        let file =
            std::env::temp_dir().join(format!("losos-backup-exclude-{}", std::process::id()));
        fs::write(
            &file,
            "# big things\nVideos\n~/Downloads/\n\n  Games # Steam\n",
        )
        .unwrap();
        assert_eq!(read_excluded(&file), ["Videos", "Downloads", "Games"]);
        fs::remove_file(file).unwrap();
    }
}
