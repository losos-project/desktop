//! Where in the repository an agent's patch may not reach.

/// What a path belongs to, for the paths that only people change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// CI itself, these checks included.
    Workflows,
    /// What the agent's work is measured by.
    Tests,
    /// Keys, certificates and what signs with them.
    Keys,
    /// The walls around apps and services, and who may do what.
    Sandbox,
    /// What other agents and developers' tools obey.
    Tools,
    /// The pinned sources, whose hashes a person looks at.
    Pins,
}

impl Place {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Workflows => "part of CI",
            Self::Tests => "a test",
            Self::Keys => "about keys or signatures",
            Self::Sandbox => "part of a sandbox or of who may do what",
            Self::Tools => "read by developers' tools and agents",
            Self::Pins => "a pinned source",
        }
    }

    /// Case is ignored: some systems take `.GitHub` for `.github`.
    pub fn of(path: &str) -> Option<Self> {
        let path = path.to_lowercase();
        let parts: Vec<_> = path.split('/').collect();
        let name = *parts.last()?;
        let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
        let starts = |folders: &[&str]| folders.iter().any(|folder| path.starts_with(folder));
        let any = |words: &[&str]| words.iter().any(|word| path.contains(word));

        if parts.contains(&"locales") && extension == "toml" {
            // Translations, in folders that are called as the crates are.
            None
        } else if starts(&[".github/", "tools/", "scripts/"]) {
            Some(Self::Workflows)
        } else if parts.iter().any(|part| matches!(*part, "tests" | "test"))
            || matches!(name, "tests.rs" | "test.rs")
            || any(&["_test.", ".test.", "tests_", "-test."])
        {
            Some(Self::Tests)
        } else if matches!(
            extension,
            "asc" | "gpg" | "pgp" | "pem" | "key" | "crt" | "cer" | "der" | "pub" | "sig"
        ) || any(&[
            "secure-boot",
            "release-key",
            "signed",
            "-sign",
            "secret",
            "credential",
        ]) {
            Some(Self::Keys)
        } else if any(Self::walls()) {
            Some(Self::Sandbox)
        } else if parts[0].starts_with('.')
            || name.starts_with(".git")
            || matches!(name, "claude.md" | "agents.md" | "clippy.toml")
        {
            Some(Self::Tools)
        } else if extension == "lock"
            || matches!(name, "flake.nix" | "build.rs")
            || starts(&["nixos/pkgs/sources"])
        {
            Some(Self::Pins)
        } else {
            None
        }
    }

    const fn walls() -> &'static [&'static str] {
        &[
            "sandbox",
            "seccomp",
            "system-calls",
            "landlock",
            "apparmor",
            "polkit",
            "privilege",
            "hardening",
            "permission",
            "allocator",
            "malloc",
            "nixos/flatpak-exceptions",
            "nixos/modules/flatpak",
            "nixos/pkgs/flatpak",
            "nixos/patches/",
            "losos-security",
            "losos-admin",
            "losos-app-machine/src/limits",
            "losos-app-machine/src/inside",
            "losos-app-machine/src/walls",
            "pam",
            "firewall",
        ]
    }
}
