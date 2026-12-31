//! Patches staged in a real repository.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::Command;

use agent_guard::{Outcome, Patch};

/// A repository with one commit, removed when the test ends.
struct Repository(PathBuf);

impl Repository {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("agent-guard-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let repository = Self(folder);
        repository.git(&["init", "--quiet"]);
        repository.write("src/a.rs", "one\ntwo\n");
        repository.git(&["add", "--all"]);
        let who = [
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@example.org",
            "-c",
            "commit.gpgsign=false",
        ];
        repository.git(&[&who[..], &["commit", "--quiet", "--message=a"]].concat());
        repository
    }

    fn git(&self, arguments: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(&self.0)
            .args(arguments)
            .status();
        assert!(status.unwrap().success());
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn outcome(&self) -> Outcome {
        self.git(&["add", "--all"]);
        Patch::staged(self.0.to_str().unwrap()).unwrap().outcome()
    }

    fn reasons(&self) -> Vec<String> {
        match self.outcome() {
            Outcome::Passed(paths) => panic!("this passed: {paths}"),
            Outcome::Refused(reasons) => reasons,
        }
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn a_small_fix_passes_with_its_paths() {
    let repository = Repository::new("fix");
    repository.write("src/a.rs", "one\nthree\n");
    repository.write("docs/ž b.md", "new\n");
    assert_eq!(
        repository.outcome(),
        Outcome::Passed("docs/ž b.md\nsrc/a.rs\n".into())
    );
}

#[test]
fn what_only_people_change_is_refused() {
    let repository = Repository::new("places");
    let paths = [
        (".github/workflows/ci.yml", "part of CI"),
        (".GitHub/workflows/ci.yml", "part of CI"),
        ("tools/agent-guard/src/place.rs", "part of CI"),
        ("nixos/tests/boot.nix", "a test"),
        ("src/losos-app-machine/src/hold/tests.rs", "a test"),
        ("nixos/modules/losos-gpgkey.asc", "keys"),
        ("nixos/modules/flatpak-sandbox.nix", "a sandbox"),
        ("nixos/pkgs/flatpak/runtime.nix", "a sandbox"),
        ("nixos/modules/allocator.nix", "a sandbox"),
        ("nixos/patches/flatpak-sandbox.patch", "a sandbox"),
        ("nixos/flatpak-exceptions/org.example.Paint", "a sandbox"),
        ("src/.gitattributes", "developers' tools"),
        ("CLAUDE.md", "developers' tools"),
        ("Cargo.lock", "a pinned source"),
    ];
    for (path, reason) in paths {
        repository.write(path, "changed\n");
        let reasons = repository.reasons();
        assert!(
            reasons
                .iter()
                .any(|r| r.contains(path) && r.contains(reason)),
            "{path}: {reasons:?}"
        );
        std::fs::remove_file(repository.0.join(path)).unwrap();
    }
}

#[test]
fn links_programs_and_binaries_are_refused() {
    let repository = Repository::new("kinds");
    symlink("/etc/passwd", repository.0.join("link")).unwrap();
    repository.write("run", "#!/bin/sh\n");
    let run = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(repository.0.join("run"), run).unwrap();
    repository.write("picture", "\0\u{1}");
    let expected = [
        "`link` would be a link",
        "`run` would become a program",
        "it has a file that is not text",
    ];
    assert_eq!(repository.reasons(), expected);
}

#[test]
fn a_large_patch_is_refused() {
    let repository = Repository::new("large");
    repository.write("src/a.rs", &"line\n".repeat(700));
    for number in 0..20 {
        repository.write(&format!("src/{number}.rs"), "-- a\n");
    }
    let expected = [
        "it changes 21 files, and 20 is the most",
        "it changes 722 lines, and 600 is the most",
    ];
    assert_eq!(repository.reasons(), expected);
}

#[test]
fn code_that_is_not_what_it_looks_like_is_refused() {
    let repository = Repository::new("hidden");
    repository.write("src/a.rs", "if admin \u{202E} { // \n");
    assert_eq!(
        repository.reasons(),
        ["it adds characters that no screen shows"]
    );
}

#[test]
fn a_task_can_be_about_some_folders_alone() {
    let repository = Repository::new("only");
    let only = [
        "src/losos-app-machine/src/",
        "nixos/flatpak-exceptions/",
        "!src/losos-app-machine/src/tools.rs",
    ];
    let outcome = |path: &str| {
        repository.write(path, "changed\n");
        repository.git(&["add", "--all"]);
        let patch = Patch::staged(repository.0.to_str().unwrap()).unwrap();
        std::fs::remove_file(repository.0.join(path)).unwrap();
        patch.within(&only).outcome()
    };
    for path in [
        "src/losos-app-machine/src/x11.rs",
        "nixos/flatpak-exceptions/org.example.Paint",
    ] {
        assert_eq!(outcome(path), Outcome::Passed(format!("{path}\n")));
    }
    // Its sandbox is still for people, and so are what is kept out and the
    // rest of the tree.
    for path in [
        "src/losos-app-machine/src/tools.rs",
        "src/losos-app-machine/src/walls.rs",
        "src/losos-portal/src/main.rs",
        "nixos/modules/flatpak-sandbox.nix",
    ] {
        assert!(matches!(outcome(path), Outcome::Refused(_)), "{path}");
    }
}
