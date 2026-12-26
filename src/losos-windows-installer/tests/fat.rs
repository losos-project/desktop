//! A FAT partition formatted, filled and read back on a disk image.
use std::fs;
use std::io::Read;

use fatfs::{FatType, FileSystem, FsOptions};

use losos_windows_installer::disk::{Device, Window};
use losos_windows_installer::fat::{format, put, remove};
use losos_windows_installer::install::EspFile;

#[test]
fn formats_and_fills_a_partition() {
    let dir = std::env::temp_dir().join(format!("losos-fat-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let image = dir.join("disk.img");
    let uki = dir.join("uki.efi");
    let payload: Vec<u8> = (0..300_000u32).map(|i| (i * 7).to_le_bytes()[0]).collect();
    fs::write(&uki, &payload).unwrap();
    let file = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&image)
        .unwrap();
    file.set_len(600 << 20).unwrap();
    let mut device = Device::new(file, 512);

    let start = 1 << 20;
    let len = 512 << 20;
    format(
        &mut device,
        start,
        len,
        *b"LOSOS BOOT ",
        &[("EFI/Linux/losos-desktop_1.efi", &uki)],
    )
    .unwrap();
    let esp = |path: &str, bytes: &'static [u8], replace| EspFile {
        path: path.into(),
        bytes,
        replace,
    };
    let created = put(
        &mut device,
        start,
        len,
        &[esp("loader/loader.conf", b"timeout 3\n", false)],
    )
    .unwrap();
    assert_eq!(created, vec!["loader/loader.conf".to_owned()]);
    // Not replaced, and not reported as created a second time.
    let created = put(
        &mut device,
        start,
        len,
        &[esp("loader/loader.conf", b"timeout 9\n", false)],
    )
    .unwrap();
    assert_eq!(created, [""; 0]);

    let fs = FileSystem::new(Window::new(&mut device, start, len), FsOptions::new()).unwrap();
    assert_eq!(fs.fat_type(), FatType::Fat32);
    let mut back = Vec::new();
    fs.root_dir()
        .open_file("EFI/Linux/losos-desktop_1.efi")
        .unwrap()
        .read_to_end(&mut back)
        .unwrap();
    assert_eq!(back, payload);
    let mut conf = String::new();
    fs.root_dir()
        .open_file("loader/loader.conf")
        .unwrap()
        .read_to_string(&mut conf)
        .unwrap();
    assert_eq!(conf, "timeout 3\n");
    drop(fs);
    remove(&mut device, start, len, &["loader/loader.conf".into()]).unwrap();
    let fs = FileSystem::new(Window::new(&mut device, start, len), FsOptions::new()).unwrap();
    assert!(fs.root_dir().open_dir("loader").is_err());
    assert!(fs.root_dir().open_dir("EFI/Linux").is_ok());
    drop(fs);
    fs::remove_dir_all(&dir).unwrap();
}
