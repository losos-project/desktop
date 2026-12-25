//! Choosing what to download, and what a failed download says.
use losos_installer::{github, install, stage};

fn file(urls: &[&str], size: u64) -> github::File {
    github::File {
        urls: urls.iter().map(|u| (*u).to_owned()).collect(),
        size,
    }
}

#[test]
fn only_what_the_transfers_read_is_fetched() {
    let mut files = std::collections::BTreeMap::new();
    for name in [
        "SHA256SUMS",
        "SHA256SUMS.gpg",
        "os_1.0_usr_u1.raw.xz",
        "os_1.0_x86_64.efi",
        "os_1.0_x86_64-installer.iso",
        "os_1.1_usr_u2.raw.xz",
        "os_1.1_x86_64.efi",
        "os_1.2_usr_u3.raw.xz",
    ] {
        files.insert(
            name.to_owned(),
            file(&[&format!("https://g.example/{name}")], 1),
        );
    }
    let patterns = [
        "os_@v_usr_@u.raw.xz".to_owned(),
        "os_@v_x86_64.efi".to_owned(),
    ];

    let names = |picked: std::collections::BTreeMap<String, github::File>| {
        picked.into_keys().collect::<Vec<_>>()
    };
    // The release's own version, and nothing else of it: no ISO.
    assert_eq!(
        names(stage::wanted(&files, &patterns, Some("1.0")).unwrap()),
        [
            "SHA256SUMS",
            "SHA256SUMS.gpg",
            "os_1.0_usr_u1.raw.xz",
            "os_1.0_x86_64.efi"
        ]
    );
    // The channel's newest with every file: 1.2 has no UKI.
    assert_eq!(
        names(stage::wanted(&files, &patterns, None).unwrap()),
        [
            "SHA256SUMS",
            "SHA256SUMS.gpg",
            "os_1.1_usr_u2.raw.xz",
            "os_1.1_x86_64.efi"
        ]
    );
    assert!(stage::wanted(&files, &patterns, Some("1.2")).is_err());
    files.remove("SHA256SUMS.gpg");
    assert!(stage::wanted(&files, &patterns, Some("1.0")).is_err());
}

#[test]
fn the_channel_index_reads_as_files() {
    let files = stage::index_files(
        "SHA256SUMS 1096 https://g.example/t/SHA256SUMS-x86_64\n\
         os_usr.raw.xz 30 https://g.example/t/os_usr.raw.xz.part-00 https://g.example/t/os_usr.raw.xz.part-01\n\
         broken\n\
         nosize x https://g.example/t/nosize\n",
    );
    assert_eq!(files.len(), 2);
    assert_eq!(files["SHA256SUMS"].size, 1096);
    assert_eq!(
        files["os_usr.raw.xz"].urls,
        [
            "https://g.example/t/os_usr.raw.xz.part-00",
            "https://g.example/t/os_usr.raw.xz.part-01"
        ]
    );
}

#[test]
fn aria2_saves_every_part_under_its_own_name() {
    let mut files = std::collections::BTreeMap::new();
    files.insert(
        "os_usr.raw.xz".to_owned(),
        file(
            &[
                "https://g.example/t/os_usr.raw.xz.part-00",
                "https://g.example/t/os_usr.raw.xz.part-01?x=1",
            ],
            30,
        ),
    );
    files.insert(
        "SHA256SUMS".to_owned(),
        file(&["https://g.example/t/SHA256SUMS-x86_64"], 1),
    );
    assert_eq!(
        stage::aria2_input(&files),
        "https://g.example/t/SHA256SUMS-x86_64\n  out=SHA256SUMS-x86_64\n\
         https://g.example/t/os_usr.raw.xz.part-00\n  out=os_usr.raw.xz.part-00\n\
         https://g.example/t/os_usr.raw.xz.part-01?x=1\n  out=os_usr.raw.xz.part-01\n"
    );
    // A 2.5 GiB /usr gets its own size, ext4's share and some room on top.
    let mut usr = std::collections::BTreeMap::new();
    usr.insert(
        "u".to_owned(),
        file(&["https://g.example/u"], 2_621_440_000),
    );
    let size = stage::scratch_size(&usr);
    assert_eq!(size % (1 << 20), 0);
    assert!(size > 2_621_440_000 + (256 << 20));
    assert!(size < 4 << 30);
    assert!((1..=stage::MAX_CONNECTIONS).contains(&stage::connections()));
}

#[test]
fn a_refused_download_is_explained_in_plain_words() {
    let after = install::explain_failure("systemd-sysupdate failed (exit status: 1)", false);
    assert!(!after.contains("systemd-sysupdate"), "{after}");
    assert!(after.contains("partitioned"), "{after}");

    let before = install::explain_failure("curl failed (exit status: 22)", true);
    assert!(
        before.contains("nothing on the disk was changed"),
        "{before}"
    );
    assert!(!before.contains("curl failed"), "{before}");

    // A disk that is busy is not a download failure, and the reason stays.
    let busy =
        "vda has a partition in use, so it cannot be erased: blockdev failed (exit status: 1)";
    assert_eq!(install::explain_failure(busy, true), busy);
}
