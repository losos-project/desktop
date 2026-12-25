//! sysupdate's transfers: written for the chosen disk, and read for what
//! they match.
use std::fs;

use losos_installer::{install, stage};

use crate::scratch::Scratch;

#[test]
fn transfers_name_the_chosen_disk() {
    let dir = Scratch::new("transfers");
    dir.write(
        "templates/20-usr.transfer",
        "[Target]\nType=partition\nPath=@TARGET@\n",
    );
    dir.write(
        "templates/30-uki.transfer",
        "[Target]\nType=regular-file\nPath=/run/esp/EFI/Linux\n",
    );
    dir.write("templates/README", "not a transfer @TARGET@\n");
    // A stale file from an earlier attempt must not survive into this one.
    dir.write("out/10-old.transfer", "stale\n");

    install::render_transfers(
        &dir.0.join("templates"),
        &dir.0.join("out"),
        "/dev/nvme0n1",
        install::Source::Channel,
    )
    .unwrap();
    let mut names: Vec<_> = fs::read_dir(dir.0.join("out"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["20-usr.transfer", "30-uki.transfer"]);
    assert_eq!(
        fs::read_to_string(dir.0.join("out/20-usr.transfer")).unwrap(),
        "[Target]\nType=partition\nPath=/dev/nvme0n1\n"
    );
    assert!(
        install::render_transfers(
            &dir.0.join("out/none"),
            &dir.0.join("o2"),
            "/dev/sda",
            install::Source::Channel
        )
        .is_err()
    );
}

#[test]
fn the_github_release_replaces_only_the_url() {
    let dir = Scratch::new("mirror");
    let template = "[Transfer]\nVerify=true\n\n[Source]\nMatchPattern=losos_@v.raw.xz\n\
         Path=https://proxy.example/updates/nightly/x86_64/\nType=url-file\n\n\
         [Target]\nPath=@TARGET@\nType=partition\n";
    dir.write("templates/20-usr.transfer", template);
    install::render_transfers(
        &dir.0.join("templates"),
        &dir.0.join("out"),
        "/dev/vda",
        install::Source::Mirror {
            url: "https://proxy.example/updates/nightly/x86_64/",
            mirror: "http://127.0.0.1:4321/",
        },
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(dir.0.join("out/20-usr.transfer")).unwrap(),
        template
            .replace(
                "https://proxy.example/updates/nightly/x86_64/",
                "http://127.0.0.1:4321/"
            )
            .replace("@TARGET@", "/dev/vda")
    );
}

#[test]
fn sources_are_read_from_the_transfers() {
    let dir = Scratch::new("patterns");
    dir.write(
        "10-usr.transfer",
        "[Source]\nType=url-file\nPath=@URL@\nMatchPattern=os_@v_usr_@u.raw.xz\n\
         [Target]\nType=partition\nMatchPattern=os_@v\n",
    );
    dir.write(
        "30-uki.transfer",
        "[Transfer]\nProtectVersion=%A\n[Source]\nMatchPattern=os_@v_x86_64.efi\n\
         [Target]\nMatchPattern=os_@v+@l-@d.efi os_@v.efi\n",
    );
    dir.write("README", "MatchPattern=not_a_transfer\n");
    assert_eq!(
        stage::source_patterns(&dir.0).unwrap(),
        ["os_@v_usr_@u.raw.xz", "os_@v_x86_64.efi"]
    );
}

#[test]
fn a_pattern_gives_the_version_it_matched() {
    let v = |p, n| stage::version_of(p, n);
    assert_eq!(
        v(
            "os_@v_usr-x86-64_@u.raw.xz",
            "os_20261016.232901_usr-x86-64_0b8e4a52-6c5c-4a1e-9f4e-0d1c2b3a4f5e.raw.xz"
        )
        .as_deref(),
        Some("20261016.232901")
    );
    // The version has dots in it, and so does what follows it.
    assert_eq!(
        v("os_@v.cmdline", "os_20261016.232901.cmdline").as_deref(),
        Some("20261016.232901")
    );
    assert_eq!(
        v("os_@v_x86_64.efi", "os_20261016.232901_riscv64.efi"),
        None
    );
    assert_eq!(v("os_@v_x86_64.efi", "os__x86_64.efi"), None);
    assert_eq!(v("a@@b", "a@b").as_deref(), Some(""));
}
