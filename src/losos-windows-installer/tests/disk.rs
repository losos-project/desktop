//! Writing into partitions of a disk image: whole sectors, bytes through
//! them, and a compressed image.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

use losos_windows_installer::disk::{Device, Window, write_xz};

fn device(len: u64, sector: u64) -> (tempdir::Dir, Device) {
    let dir = tempdir::Dir::new();
    let path = dir.0.join("disk.img");
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .unwrap();
    file.set_len(len).unwrap();
    (dir, Device::new(file, sector))
}

mod tempdir {
    use std::path::PathBuf;
    pub struct Dir(pub PathBuf);
    impl Dir {
        pub fn new() -> Dir {
            use std::sync::atomic::{AtomicU32, Ordering};
            static N: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "losos-windows-installer-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&path).unwrap();
            Dir(path)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[test]
fn refuses_unaligned_access() {
    let (_dir, mut dev) = device(8192, 512);
    assert!(dev.write_at(1, &[0; 512]).is_err());
    assert!(dev.write_at(0, &[0; 100]).is_err());
    assert!(dev.write_at(512, &[0; 1024]).is_ok());
}

#[test]
fn window_writes_bytes_through_whole_sectors() {
    let (_dir, mut dev) = device(16 * 4096, 4096);
    dev.write_at(4096, &[7u8; 4096]).unwrap();
    {
        let mut w = Window::new(&mut dev, 4096, 8192);
        w.seek(SeekFrom::Start(10)).unwrap();
        w.write_all(b"hello").unwrap();
        w.seek(SeekFrom::Start(4094)).unwrap();
        w.write_all(b"span").unwrap();
        assert!(w.seek(SeekFrom::Start(8193)).is_err());
        w.seek(SeekFrom::Start(8190)).unwrap();
        assert!(w.write_all(b"past the end").is_err());
    }
    let mut back = vec![0u8; 8192];
    dev.read_at(4096, &mut back).unwrap();
    assert_eq!(&back[..10], &[7u8; 10]);
    assert_eq!(&back[10..15], b"hello");
    assert_eq!(&back[15..4094], &[7u8; 4079][..]);
    assert_eq!(&back[4094..4098], b"span");
    let mut w = Window::new(&mut dev, 4096, 8192);
    w.seek(SeekFrom::Start(9)).unwrap();
    let mut got = [0u8; 7];
    w.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"\x07hello\x07");
}

#[test]
fn writes_an_xz_image_into_its_partition() {
    let dir = tempdir::Dir::new();
    let raw: Vec<u8> = (0..3 * 1024 * 1024 + 100)
        .map(|i| (i % 251) as u8)
        .collect();
    let xz = dir.0.join("part.raw.xz");
    let mut encoder = liblzma::write::XzEncoder::new(File::create(&xz).unwrap(), 1);
    std::io::Write::write_all(&mut encoder, &raw).unwrap();
    encoder.finish().unwrap();

    let (_d, mut dev) = device(8 << 20, 512);
    let mut last = (0, 0);
    let written = write_xz(&mut dev, 1 << 20, 4 << 20, &xz, |a, b| last = (a, b)).unwrap();
    assert_eq!(written, (raw.len() as u64).div_ceil(512) * 512);
    assert_eq!(last.0, last.1);
    let mut full = vec![0u8; written as usize];
    dev.read_at(1 << 20, &mut full).unwrap();
    assert_eq!(&full[..raw.len()], &raw[..]);
    assert!(full[raw.len()..].iter().all(|&b| b == 0));

    // The same image into a partition one sector too small is refused.
    let small = (raw.len() as u64).div_ceil(512) * 512 - 512;
    assert!(write_xz(&mut dev, 1 << 20, small, &xz, |_, _| ()).is_err());
}
