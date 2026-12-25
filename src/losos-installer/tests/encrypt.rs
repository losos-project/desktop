//! The PIN, the recovery key, root's device, and when encryption is offered.
use std::fs;
use std::path::PathBuf;

use losos_installer::encrypt::{check_pin, is_recovery_key, possible, root_node};

#[test]
fn pins() {
    assert!(check_pin("12345").is_err());
    assert!(check_pin("123456").is_ok());
    assert!(check_pin("correct horse").is_ok());
    assert!(check_pin("1234\n567").is_err());
}

#[test]
fn recovery_keys() {
    assert!(is_recovery_key(
        "fgbjnkrc-ccjhnveb-nhtfjlbh-hddrcckj-ihlukeen-tjbhvjfh-gdkrlfuf-lrrrrhbj"
    ));
    assert!(!is_recovery_key("fgbjnkrc-ccjhnveb"));
    assert!(!is_recovery_key(""));
}

#[test]
fn finds_root() {
    let json = r#"[{"type":"esp","node":"/dev/vda2"},{"type":"root-x86-64","node":"/dev/vda7"},{"type":"home","node":"/dev/vda8"}]"#;
    assert_eq!(root_node(json).unwrap(), PathBuf::from("/dev/vda7"));
    assert!(root_node("[]").is_err());
}

#[test]
fn needs_a_tpm_and_uefi() {
    let dir = std::env::temp_dir().join(format!("losos-encrypt-{}", std::process::id()));
    let (sys, dev) = (dir.join("sys"), dir.join("dev"));
    fs::create_dir_all(sys.join("firmware")).unwrap();
    fs::create_dir_all(&dev).unwrap();
    assert!(!possible(&sys, &dev));
    fs::write(dev.join("tpmrm0"), "").unwrap();
    assert!(!possible(&sys, &dev));
    fs::create_dir_all(sys.join("firmware/efi")).unwrap();
    assert!(possible(&sys, &dev));
    fs::remove_dir_all(&dir).unwrap();
}
