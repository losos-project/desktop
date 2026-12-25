//! The load options built and read, against what efibootmgr and Windows write.
use super::*;

fn esp() -> Partition {
    Partition {
        number: 1,
        start_lba: 2048,
        size_lba: 204_800,
        uuid: Guid::parse_str("e41f8688-063e-4898-bf2a-d33537e9ecb3").unwrap(),
    }
}

#[test]
fn builds_what_efibootmgr_builds() {
    let option = load_option("LosOS", &esp(), r"\EFI\systemd\systemd-bootx64.efi").unwrap();
    // Attributes, then the device path's length: 42 (disk) + 4 + 66
    // (file, 32 characters and a NUL) + 4 (end).
    assert_eq!(&option[..4], &[1, 0, 0, 0]);
    assert_eq!(u16::from_le_bytes([option[4], option[5]]), 42 + 4 + 66 + 4);
    assert_eq!(&option[6..18], &ucs2("LosOS")[..]);
    let path = &option[18..];
    assert_eq!(&path[..4], &[0x04, 0x01, 42, 0]);
    assert_eq!(&path[4..8], &1u32.to_le_bytes());
    assert_eq!(&path[8..16], &2048u64.to_le_bytes());
    assert_eq!(&path[16..24], &204_800u64.to_le_bytes());
    assert_eq!(
        &path[24..40],
        &[
            0x88, 0x86, 0x1f, 0xe4, 0x3e, 0x06, 0x98, 0x48, 0xbf, 0x2a, 0xd3, 0x35, 0x37, 0xe9,
            0xec, 0xb3
        ]
    );
    assert_eq!(&path[40..42], &[2, 2]);
    assert_eq!(&path[42..46], &[0x04, 0x04, 70, 0]);
    assert_eq!(&path[path.len() - 4..], &[0x7f, 0xff, 4, 0]);
    assert_eq!(description(&option).as_deref(), Some("LosOS"));
    assert_eq!(
        file_path(&option).as_deref(),
        Some(r"\EFI\systemd\systemd-bootx64.efi")
    );
}

#[test]
fn puts_an_entry_first_once() {
    assert_eq!(with_first(&[3, 0, 7], 7), vec![7, 3, 0]);
    assert_eq!(with_first(&[3, 0], 9), vec![9, 3, 0]);
    assert_eq!(parse_order(&encode_order(&[0x10, 0x2])), vec![0x10, 0x2]);
    assert_eq!(boot_variable(0x1a), "Boot001A");
}

#[test]
fn swaps_the_file_in_windows_boot_managers_entry() {
    // A firmware's entry: a PCI and NVMe hardware path before the
    // partition, then Windows' boot manager.
    let mut windows = load_option(
        "Windows Boot Manager",
        &esp(),
        r"\EFI\Microsoft\Boot\bootmgfw.efi",
    )
    .unwrap();
    let hardware = [0x02, 0x01, 0x0c, 0x00, 0xd0, 0x41, 0x03, 0x0a, 0, 0, 0, 0];
    let description_end = 6 + ucs2("Windows Boot Manager").len();
    windows.splice(description_end..description_end, hardware);
    let len = u16::from_le_bytes([windows[4], windows[5]]) + u16::try_from(hardware.len()).unwrap();
    windows[4..6].copy_from_slice(&len.to_le_bytes());

    let ours = beside(
        &windows,
        esp().uuid,
        "LosOS",
        r"\EFI\systemd\systemd-bootx64.efi",
    )
    .unwrap();
    let n = nodes(&ours).unwrap();
    assert_eq!(n.len(), 3);
    assert_eq!((n[0].kind, n[0].sub), (0x02, 0x01));
    assert_eq!(n[1].hard_drive_uuid(), Some(esp().uuid));
    assert_eq!(description(&ours).as_deref(), Some("LosOS"));
    assert_eq!(
        file_path(&ours).as_deref(),
        Some(r"\EFI\systemd\systemd-bootx64.efi")
    );
    // Not an entry for this ESP: refused rather than guessed at.
    let other = Guid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
    assert!(beside(&windows, other, "LosOS", r"\x.efi").is_none());
}

#[test]
fn reads_nothing_from_garbage() {
    assert_eq!(file_path(&[1, 0, 0, 0, 200, 0, 65, 0, 0, 0]), None);
    assert_eq!(description(&[1, 0]), None);
}

#[test]
fn refuses_a_path_too_long_for_an_entry() {
    assert_eq!(load_option("LosOS", &esp(), &"x".repeat(1 << 15)), None);
}
