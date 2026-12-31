//! Which volumes are encrypted, and how.

use losos_filesd::{mount_options, Lock};

/// The first sector of a volume.
struct Sector([u8; 512]);

impl Sector {
    fn with(parts: &[(usize, &[u8])]) -> Self {
        let mut sector = [0; 512];
        for (at, bytes) in parts {
            sector[*at..at + bytes.len()].copy_from_slice(bytes);
        }
        Self(sector)
    }

    fn is_bitlocker(&self) -> bool {
        Lock::is_bitlocker(&mut self.0.as_slice()).unwrap()
    }
}

#[test]
fn bitlocker_is_told_from_the_start_of_a_volume() {
    let guid = b"\x3b\xd6\x67\x49\x29\x2e\xd8\x4a\x83\x99\xf6\xa3\x39\xe3\xd0\x01";
    assert!(Sector::with(&[(3, b"-FVE-FS-")]).is_bitlocker());
    assert!(Sector::with(&[(3, b"MSWIN4.1"), (424, guid)]).is_bitlocker());
    // A plain FAT from Windows 98, and NTFS.
    assert!(!Sector::with(&[(3, b"MSWIN4.1")]).is_bitlocker());
    assert!(!Sector::with(&[(3, b"NTFS    ")]).is_bitlocker());
    assert!(Lock::is_bitlocker(&mut [0; 11].as_slice()).is_err());
}

#[test]
fn an_encrypted_volume_is_not_mounted_as_it_is() {
    for lock in [Lock::Luks, Lock::BitLocker] {
        assert_eq!(Lock::of(lock.fstype()), Some(lock));
        assert_eq!(mount_options(lock.fstype()), None);
    }
    assert_eq!(Lock::of("ntfs"), None);
}
