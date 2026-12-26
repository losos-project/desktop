//! An install onto several disks, run whole against stand-ins for the
//! programs it calls, which write down what they were asked.
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;

use losos_installer::choice::Choice;
use losos_installer::disks::Disk;
use losos_installer::encrypt::Layout;
use losos_installer::install::{self, Event, Plan};
use losos_installer::serve::Config;
use losos_installer::spread::Spread;

/// Every stand-in. repart lays out an ESP at the file `esp`, the system disk
/// has swap and a mount on it, and someone reads a partition of `busy`.
const PROGRAM: &str = r#"#!/bin/sh
dir=${0%/*}
echo "${0##*/} $*" >> "$dir/../log"
case "${0##*/} $*" in
"systemd-repart "*--json*)
    echo "[{\"type\":\"esp\",\"node\":\"$dir/../esp\",\"uuid\":\"f4535585-242a-489b-b85a-bcd198765e76\"}]" ;;
"lsblk "*PATH,MOUNTPOINTS*/system) printf '%s\n' "/dev/one [SWAP]" "/dev/two /mnt/a\\x0a/mnt/b" ;;
"flock "*/busy) exit 1 ;;
"systemd-sysupdate "*) : > "$dir/../mnt/EFI/Linux/one.efi" ;;
"lsblk "*PATH,PARTTYPE*)
    echo "/dev/home 933ac7e1-2eb4-4f13-b844-0e14e2aef915" ;;
"lsblk "*PATH,PARTLABEL*)
    echo "/dev/part losos-home-f4535585-242a-489b-b85a" ;;
esac
"#;

fn disk(dir: &Path, name: &str, gigabytes: u64) -> Disk {
    Disk {
        name: name.into(),
        path: dir.join(name),
        size: gigabytes * 1_000_000_000,
        model: String::new(),
        removable: false,
        rotational: false,
        seq: 0,
    }
}

/// Run by the test below, in a process whose PATH is the stand-ins'.
#[test]
#[ignore = "needs the stand-ins on PATH"]
fn an_install_among_stand_ins() {
    let dir = PathBuf::from(std::env::var_os("LOSOS_TEST_DIR").unwrap());
    let other = std::env::var("LOSOS_TEST_DISK").unwrap();
    let config = Config {
        name: String::new(),
        repart_definitions: dir.join("defs"),
        sysupdate_templates: dir.join("defs"),
        esp: dir.join("mnt"),
        medium: String::new(),
        work: dir.join("work"),
        source: None,
        index: None,
        local_source: None,
        bios_boot: None,
        release_repo: None,
        release_version: None,
        release_channel: None,
        report_repo: None,
        report_client_id: None,
        report_login: None,
        report_api: None,
        encryption: Some(Layout {
            definitions: dir.join("defs"),
            swap: dir.join("bin/losos-swap"),
            beside: Vec::new(),
        }),
    };
    let choice = Choice {
        system: disk(&dir, "system", 64),
        more: vec![disk(&dir, &other, 32)],
    };
    let plan = Plan {
        spread: Spread::over(&config, &choice),
        disks: choice,
        repart_definitions: config.repart_definitions,
        sysupdate_templates: config.sysupdate_templates,
        esp: config.esp,
        work: config.work,
        source: None,
        index: None,
        release: None,
        local: None,
        bios_boot: None,
        encrypt: None,
        catalogue: None,
    };
    let (events, said) = mpsc::channel();
    install::run(&plan, &events);
    let Some(Event::Finished(result)) = said.try_iter().last() else {
        panic!("an install ends with how it went");
    };
    result.unwrap();
}

/// Installs onto the files `system` and `other` as disks, and with `other`
/// "gone" there is no such file: whether that worked, and every command run.
fn install_beside(other: &str) -> (bool, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("losos-several-{}-{other}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for folder in ["bin", "defs", "work"] {
        fs::create_dir_all(dir.join(folder)).unwrap();
    }
    fs::write(dir.join("defs/10-usr.transfer"), "Path=@TARGET@\n").unwrap();
    for file in ["esp", "system", "there", "busy"] {
        fs::write(dir.join(file), "").unwrap();
    }
    for program in
        "blockdev btrfs cryptsetup findmnt flock losos-swap lsblk mount pvs swapoff sync \
                    systemd-repart systemd-sysupdate udevadm umount vgchange wipefs"
            .split_whitespace()
    {
        let path = dir.join("bin").join(program);
        fs::write(&path, PROGRAM).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::var("PATH").unwrap_or_default();
    let run = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "an_install_among_stand_ins"])
        .env("PATH", format!("{}:{path}", dir.join("bin").display()))
        .env("LOSOS_TEST_DIR", &dir)
        .env("LOSOS_TEST_DISK", other)
        .output()
        .unwrap();
    let log = fs::read_to_string(dir.join("log")).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let log = log.lines().map(str::to_owned).collect();
    (run.status.success(), log)
}

#[test]
fn no_disk_is_erased_when_another_cannot_be() {
    let erased = |line: &String| line.starts_with("wipefs") || line.starts_with("systemd-repart");
    for other in ["gone", "busy"] {
        let (installed, log) = install_beside(other);
        assert!(!installed);
        assert!(!log.iter().any(erased), "{log:#?}");
        // The system's disk was let go of all the same.
        for line in ["swapoff /dev/one", "umount -R -A /dev/two"] {
            assert!(log.iter().any(|said| said == line), "{log:#?}");
        }
    }

    let (installed, log) = install_beside("there");
    assert!(installed, "{log:#?}");
    // udev is kept off a disk while the kernel rereads its table.
    let reread: Vec<&String> = log.iter().filter(|l| l.contains("--rereadpt")).collect();
    assert_eq!(reread.len(), 2, "{log:#?}");
    assert!(
        reread.iter().all(|l| l.starts_with("udevadm lock")),
        "{log:#?}"
    );
    // Every partition's and file system's UUID is its own, in the second
    // install of a session too.
    let repart: Vec<&String> = log
        .iter()
        .filter(|line| line.starts_with("systemd-repart"))
        .collect();
    assert_eq!(repart.len(), 3, "{log:#?}");
    assert!(
        repart.iter().all(|line| line.contains("--seed=random")),
        "{repart:#?}"
    );
}
