//! A GitHub release: its tag, its files, and the mirror that serves them.
use losos_installer::{github, stage};

use crate::scratch::Scratch;

fn release_json(tag: &str, prerelease: bool, names: &[&str]) -> serde_json::Value {
    let assets: Vec<_> = names
        .iter()
        .map(|n| {
            serde_json::json!({
                "name": n,
                "browser_download_url": format!("https://github.example/{tag}/{n}"),
                "size": 10,
            })
        })
        .collect();
    serde_json::json!({"tag_name": tag, "prerelease": prerelease, "draft": false, "assets": assets})
}

#[test]
fn release_tags_come_from_the_cadence_and_version() {
    assert_eq!(
        github::release_tag("nightly", "20261010.175322").as_deref(),
        Some("nightly-20261010T1753")
    );
    assert_eq!(
        github::release_tag("weekly", "20261010.175322").as_deref(),
        Some("weekly-20261010T1753")
    );
    assert_eq!(github::release_tag("nightly", "0.1"), None);
    assert_eq!(github::release_tag("nightly", "20261010.17532x"), None);
}

#[test]
fn a_release_carries_its_version_for_its_architecture() {
    let v = "20261010.175322";
    let files = [
        "SHA256SUMS-x86_64",
        "SHA256SUMS-x86_64.gpg",
        "losos-desktop_20261010.175322_x86_64.efi",
    ];
    let draft = {
        let mut json = release_json("v9", false, &files);
        json["draft"] = true.into();
        json
    };
    assert!(github::parse_release(&draft).is_none());
    let release =
        github::parse_release(&release_json("weekly-20261010T1753", false, &files)).unwrap();
    assert!(github::carries(&release, v, "x86_64"));
    assert!(!github::carries(&release, v, "aarch64"));
    assert!(!github::carries(&release, "20261011.000000", "x86_64"));
}

#[test]
fn split_files_answer_under_their_own_name() {
    let release = github::parse_release(&release_json(
        "t",
        true,
        &[
            "SHA256SUMS-x86_64",
            "SHA256SUMS-x86_64.gpg",
            "SHA256SUMS-aarch64",
            "SHA256SUMS-aarch64.gpg",
            "a_x86_64.efi",
            "a_usr.raw.xz.part-01",
            "a_usr.raw.xz.part-00",
            "a_usr.raw.xz.part-02",
        ],
    ))
    .unwrap();
    let files = github::files(&release, "x86_64");
    let names: Vec<_> = files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "SHA256SUMS",
            "SHA256SUMS.gpg",
            "a_usr.raw.xz",
            "a_x86_64.efi"
        ]
    );
    assert_eq!(
        files["SHA256SUMS"].urls,
        ["https://github.example/t/SHA256SUMS-x86_64"]
    );
    let usr = &files["a_usr.raw.xz"];
    assert_eq!(usr.size, 30);
    assert_eq!(
        usr.urls,
        [
            "https://github.example/t/a_usr.raw.xz.part-00",
            "https://github.example/t/a_usr.raw.xz.part-01",
            "https://github.example/t/a_usr.raw.xz.part-02",
        ]
    );
}

#[test]
fn the_mirror_serves_a_split_file_whole() {
    use std::io::{Read, Write};

    let dir = Scratch::new("served");
    dir.write("u.part-00", "hello, ");
    dir.write("u.part-01", "world");
    let mut files = std::collections::BTreeMap::new();
    files.insert(
        "u.raw.xz".to_owned(),
        stage::Staged {
            paths: vec![dir.0.join("u.part-00"), dir.0.join("u.part-01")],
            size: 12,
        },
    );
    let mirror = github::Mirror::new(files).unwrap();
    let addr = mirror.url().unwrap();
    let addr = addr
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    let (events, _log) = std::sync::mpsc::channel();
    let get = |path: &str| {
        let mut stream = std::net::TcpStream::connect(&addr).unwrap();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    };
    let (whole, missing) = mirror.serve(&events, || (get("/u.raw.xz"), get("/other")));
    assert!(whole.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(whole.contains("Content-Length: 12\r\n"));
    assert!(whole.ends_with("\r\n\r\nhello, world"), "{whole:?}");
    assert!(missing.starts_with("HTTP/1.1 404"));
}
