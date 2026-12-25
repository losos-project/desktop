use std::{fs, io::Write, path::Path};

use crate::{DiskFormat, Firmware, Media, Template};

/// Whether an image with `field` written at byte `at` of its header is taken.
fn accepted(at: usize, field: &[u8]) -> bool {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("image.qcow2");
    qcow2(&path, 20);
    let mut image = fs::read(&path).unwrap();
    image[at..at + field.len()].copy_from_slice(field);
    fs::write(&path, image).unwrap();
    Template::from_image(&path, None, Firmware::Uefi).is_ok()
}

fn qcow2(path: &Path, disk_gib: u64) {
    let mut header = vec![0u8; 512];
    header[..4].copy_from_slice(b"QFI\xfb");
    header[4..8].copy_from_slice(&3u32.to_be_bytes());
    header[24..32].copy_from_slice(&(disk_gib << 30).to_be_bytes());
    fs::File::create(path).unwrap().write_all(&header).unwrap();
}

#[test]
fn a_qcow2_image_has_the_size_its_header_says() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Guest Image.qcow2");
    qcow2(&path, 20);
    let template = Template::from_image(&path, None, Firmware::Uefi).unwrap();
    assert_eq!(template.name, "guest-image");
    assert_eq!(template.format, DiskFormat::Qcow2);
    assert_eq!(template.file_size, 512);
    assert_eq!(template.disk_size, 20 << 30);
    assert_eq!(template.digest.len(), 64);
}

#[test]
fn a_raw_image_is_as_big_as_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("disk.img");
    fs::write(&path, [7; 4096]).unwrap();
    let template = Template::from_image(&path, Some("base"), Firmware::Bios).unwrap();
    assert_eq!(template.name, "base");
    assert_eq!(template.format, DiskFormat::Raw);
    assert_eq!(template.disk_size, 4096);
    assert_eq!(template.firmware, Firmware::Bios);
}

#[test]
fn the_same_bytes_have_the_same_digest() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    fs::write(&a, b"one").unwrap();
    fs::write(&b, b"one").unwrap();
    let digest = |path: &Path| {
        Template::from_image(path, Some("t"), Firmware::Uefi)
            .unwrap()
            .digest
    };
    assert_eq!(digest(&a), digest(&b));
    fs::write(&b, b"two").unwrap();
    assert_ne!(digest(&a), digest(&b));
}

#[test]
fn a_cut_qcow2_header_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cut.qcow2");
    fs::write(&path, b"QFI\xfb").unwrap();
    assert!(Template::from_image(&path, None, Firmware::Uefi).is_err());
}

#[test]
fn a_qcow2_image_that_names_another_file_is_refused() {
    let (version, backing_file, features) = (4, 8, 72);
    assert!(!accepted(backing_file, &104u64.to_be_bytes()));
    assert!(!accepted(features, &4u64.to_be_bytes()));
    // The features beside it, dirty and compression, say nothing of a file.
    assert!(accepted(features, &(1u64 | 8).to_be_bytes()));
    // Version 2 has no features: other data may follow its shorter header.
    assert!(accepted(version, &2u32.to_be_bytes()));
    assert!(!accepted(version, &1u32.to_be_bytes()));
}

#[test]
fn a_cd_is_named_after_the_link_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir
        .path()
        .join("1d1wdb48hd8yrr610k41ya5hy7v4rs2q-windows-tools.iso");
    fs::write(&file, [1u8; 2048]).unwrap();
    let link = dir.path().join("windows-tools.iso");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    let media = Media::from_image(&link).unwrap();
    assert_eq!(media.name, "windows-tools");
    assert_eq!(media.image, file.canonicalize().unwrap());
    assert_eq!(media.file_size, 2048);
    assert!(Media::from_image(&dir.path().join("missing.iso")).is_err());
}
