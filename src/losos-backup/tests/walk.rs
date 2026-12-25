//! The walk, over a home made for the test.

use std::{fs, path::PathBuf};

use losos_backup::walk::{walk, Link, Options, Tree};

fn home() -> PathBuf {
    let home = std::env::temp_dir().join(format!("losos-backup-walk-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    for dir in [
        "Documents/Taxes",
        ".cache/fontconfig",
        ".config/losos-backup",
        "src/project/.git/objects",
        "src/project/src",
        "src/worktree",
        "src/bare.git/objects",
        "src/bare.git/refs",
        "src/web/node_modules/left-pad",
        "src/rust/target/debug",
        ".var/app/org.example.App/cache",
        ".var/app/org.example.App/config",
        "Videos",
    ] {
        fs::create_dir_all(home.join(dir)).unwrap();
    }
    for (file, text) in [
        ("Documents/Taxes/2026.pdf", "%PDF"),
        ("Documents/notes.txt", "hello"),
        (".cache/fontconfig/x", "cache"),
        (".config/losos-backup/secrets.json", "{}"),
        ("src/project/README.md", "repo file"),
        ("src/worktree/.git", "gitdir: ../project/.git/worktrees/w"),
        ("src/bare.git/HEAD", "ref: refs/heads/main"),
        ("src/web/node_modules/left-pad/index.js", ""),
        (
            "src/rust/target/CACHEDIR.TAG",
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        ),
        ("src/rust/target/debug/app", "elf"),
        ("src/rust/Cargo.toml", "[package]"),
        (".var/app/org.example.App/cache/blob", ""),
        (".var/app/org.example.App/config/app.ini", ""),
        ("Videos/big.mkv", "skip me"),
    ] {
        fs::write(home.join(file), text).unwrap();
    }
    std::os::unix::fs::symlink("/nix/store", home.join("store-link")).unwrap();
    home
}

#[test]
fn walks_the_home_as_files_and_repositories() {
    let home = home();
    let options = Options {
        excluded: vec!["Videos".into()],
        repos_as_files: false,
    };
    let tree = walk(&home, &options);
    let files: Vec<&str> = tree.files.iter().map(|f| f.rel.as_str()).collect();
    assert_eq!(
        files,
        [
            ".var/app/org.example.App/config/app.ini",
            "Documents/notes.txt",
            "Documents/Taxes/2026.pdf",
            "src/rust/Cargo.toml",
        ]
    );
    assert_eq!(
        tree.dirs,
        [
            ".config",
            ".var",
            ".var/app",
            ".var/app/org.example.App",
            ".var/app/org.example.App/config",
            "Documents",
            "Documents/Taxes",
            "src",
            "src/rust",
            "src/web",
        ]
    );
    let repos: Vec<(&str, bool)> = tree
        .repos
        .iter()
        .map(|r| (r.rel.as_str(), r.bare))
        .collect();
    assert_eq!(repos, [("src/bare.git", true), ("src/project", false)]);
    assert_eq!(tree.files[1].size, 5);
    assert_eq!(
        tree.links,
        [Link {
            rel: "store-link".into(),
            target: "/nix/store".into(),
        }]
    );
    let links = tree.links_list();
    assert!(links.contains("tail -n +5 .losos-backup-links.tsv"));
    assert!(links.contains("ln -sfn -- \"$t\" \"$p\"; done && rm -- .losos-backup-links.tsv"));
    assert!(links.ends_with("\nstore-link\t/nix/store\n"));
    let special = Tree {
        links: vec![Link {
            rel: "#source".into(),
            target: "-target".into(),
        }],
        ..Tree::default()
    }
    .links_list();
    assert!(special.ends_with("\n#source\t-target\n"));

    let tree = walk(
        &home,
        &Options {
            excluded: Vec::new(),
            repos_as_files: true,
        },
    );
    assert!(tree.repos.is_empty());
    assert!(tree.files.iter().any(|f| f.rel == "src/project/README.md"));
    assert!(tree.files.iter().any(|f| f.rel == "src/worktree/.git"));
    fs::remove_dir_all(home).unwrap();
}
