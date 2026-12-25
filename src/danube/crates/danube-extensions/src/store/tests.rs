use std::io::Cursor;

use super::super::crx::tests::Signer;
use super::*;

/// A zip of `files`, stored or deflated; a name ending in `/` is a
/// directory entry.
fn zip_of(files: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    let method = if deflate {
        zip::CompressionMethod::Deflated
    } else {
        zip::CompressionMethod::Stored
    };
    let options = zip::write::SimpleFileOptions::default().compression_method(method);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        if name.ends_with('/') {
            writer.add_directory(*name, options).unwrap();
        } else {
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

const MANIFEST: &[u8] = br#"{"manifest_version": 3, "name": "Test", "version": "1.0"}"#;
/// A manifest with a key of its own choosing.
const CLAIMS: &[u8] =
    br#"{"manifest_version": 3, "name": "Test", "version": "1.0", "key": "c29tZW9uZSBlbHNl"}"#;

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("danube-store-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn installs_a_zip_under_its_chrome_id() {
    let home = temp_home("zip");
    let zip = zip_of(&[("manifest.json", MANIFEST), ("bg.js", b"1")], true);
    let file = home.join("ext.zip");
    fs::write(&file, zip).unwrap();
    let store = Store::new(&home);
    let installed = store.install(&file, Replace::Proven, "en").unwrap();
    assert_eq!(installed.id.len(), 32);
    assert!(installed.dir.join("bg.js").exists());
    assert!(installed.enabled);
    assert_eq!(store.list("en").len(), 1);
    store.set_enabled(&installed.id, false).unwrap();
    assert!(!store.list("en")[0].enabled);
    store.uninstall(&installed.id).unwrap();
    assert!(store.list("en").is_empty());
}

#[test]
fn hoists_a_folder_and_reads_crx() {
    let home = temp_home("crx");
    let zip = zip_of(&[("ext/", b""), ("ext/manifest.json", MANIFEST)], false);
    let file = home.join("ext.crx");
    fs::write(&file, Signer::new().package(&zip)).unwrap();
    let installed = Store::new(&home)
        .install(&file, Replace::Proven, "en")
        .unwrap();
    assert!(installed.dir.join("manifest.json").exists());
    assert!(!installed.dir.join("ext").exists());
}

#[test]
fn names_a_crx3_by_the_key_that_signed_it() {
    let home = temp_home("crxkey");
    let signer = Signer::new();
    let file = home.join("ext.crx");
    let expected: String = signer
        .id()
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .map(|n| (b'a' + n) as char)
        .collect();
    let store = Store::new(&home);
    // Whatever key its manifest claims, and a second time over itself.
    for manifest in [MANIFEST, CLAIMS] {
        fs::write(
            &file,
            signer.package(&zip_of(&[("manifest.json", manifest)], false)),
        )
        .unwrap();
        let installed = store.install(&file, Replace::Proven, "en").unwrap();
        assert_eq!(installed.id, expected);
        // Kept in the manifest, so the id survives the next start.
        assert_eq!(installed.manifest.id(), expected);
    }
    assert_eq!(store.list("en").len(), 1);
}

#[test]
fn an_unsigned_package_replaces_nothing_unasked() {
    let home = temp_home("unproven");
    let store = Store::new(&home);
    let file = home.join("ext.zip");
    fs::write(
        &file,
        zip_of(&[("manifest.json", CLAIMS), ("old.js", b"1")], false),
    )
    .unwrap();
    let first = store.install(&file, Replace::Proven, "en").unwrap();
    fs::write(&file, zip_of(&[("manifest.json", CLAIMS)], false)).unwrap();
    let refused = store.install(&file, Replace::Proven, "en");
    assert!(matches!(refused, Err(Error::Unproven { id, .. }) if id == first.id));
    assert!(first.dir.join("old.js").exists());
    let second = store.install(&file, Replace::Anything, "en").unwrap();
    assert_eq!(second.id, first.id);
    assert!(!second.dir.join("old.js").exists());
}

#[test]
fn refuses_escaping_paths() {
    let home = temp_home("escape");
    let store = Store::new(&home);
    for evil in ["../evil.js", "/evil.js"] {
        let zip = zip_of(&[(evil, b"1"), ("manifest.json", MANIFEST)], false);
        let file = home.join("ext.zip");
        fs::write(&file, zip).unwrap();
        assert!(matches!(
            store.install(&file, Replace::Proven, "en"),
            Err(Error::Path(_))
        ));
        assert!(!home.join("evil.js").exists());
        assert!(store.list("en").is_empty());
    }
}
