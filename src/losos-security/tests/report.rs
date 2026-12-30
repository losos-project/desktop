//! The report, against fixture trees.
//!
//! `--root` makes every path relative, so a directory of files is a machine.
//! The checks have their own tests in losos-project/common. These hold what
//! this program makes of a finding: the result and the flag a panel reads.

use std::fs;
use std::path::{Path, PathBuf};

use losos_security::attr::{Attr, AttrResult};
use losos_security::report::Report;

fn write(root: &Path, relative: &str, contents: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn fixture(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("losos-security-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

/// A machine with everything on.
fn hardened(name: &str) -> PathBuf {
    let root = fixture(name);
    // Secure Boot: four attribute bytes then the value.
    write(
        &root,
        "sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c",
        &[0x06, 0x00, 0x00, 0x00, 0x01],
    );
    write(&root, "sys/class/tpm/tpm0/tpm_version_major", b"2\n");
    write(
        &root,
        "sys/kernel/security/tpm0/binary_bios_measurements",
        b"\x00",
    );
    write(
        &root,
        "sys/block/dm-0/dm/uuid",
        b"CRYPT-LUKS2-deadbeef-root\n",
    );
    write(&root, "sys/block/dm-0/dm/name", b"root\n");
    write(&root, "sys/block/dm-1/dm/uuid", b"CRYPT-VERITY-cafe-usr\n");
    write(
        &root,
        "sys/kernel/security/lockdown",
        b"none [integrity] confidentiality\n",
    );
    write(&root, "sys/module/module/parameters/sig_enforce", b"Y\n");
    write(&root, "sys/class/iommu/dmar0/.keep", b"");
    write(&root, "proc/sys/kernel/kptr_restrict", b"2\n");
    write(&root, "proc/sys/kernel/dmesg_restrict", b"1\n");
    write(&root, "proc/sys/kernel/unprivileged_bpf_disabled", b"2\n");
    write(&root, "proc/sys/net/core/bpf_jit_harden", b"2\n");
    root
}

fn report(root: &Path) -> Report {
    Report::of(root.to_str().unwrap())
}

fn find(root: &Path, id: &str) -> Attr {
    report(root)
        .attrs()
        .into_iter()
        .find(|a| a.appstream_id == format!("io.losos.SecurityAttr.{id}"))
        .unwrap_or_else(|| panic!("no check produced {id}"))
}

/// Each check, what fwupd calls it when it passes, and on an empty tree.
fn wording() -> [(&'static str, AttrResult, AttrResult); 12] {
    use AttrResult::{
        Enabled, Encrypted, Found, Locked, NotEnabled, NotEncrypted, NotFound, NotValid, Valid,
    };
    [
        ("SecureBoot", Enabled, NotFound),
        ("Tpm20", Found, NotFound),
        ("MeasuredBoot", Enabled, NotEnabled),
        ("DiskEncryption", Encrypted, NotEncrypted),
        ("VerityUsr", Valid, NotValid),
        ("KernelLockdown", Locked, NotFound),
        ("ModuleSigning", Enabled, NotEnabled),
        ("Iommu", Enabled, NotEnabled),
        ("KptrRestrict", Enabled, NotEnabled),
        ("DmesgRestrict", Enabled, NotEnabled),
        ("UnprivilegedBpf", Enabled, NotEnabled),
        ("BpfJitHarden", Enabled, NotEnabled),
    ]
}

#[test]
fn a_hardened_machine_passes_everything() {
    let root = hardened("hardened");
    for (id, met, _) in wording() {
        let attr = find(&root, id);
        assert!(attr.success, "{id} failed: {}", attr.evidence);
        assert_eq!(attr.result, met, "{id}");
    }
    assert_eq!(report(&root).attrs().len(), wording().len());
    assert_eq!(report(&root).overall_level(), 3);
}

#[test]
fn an_empty_machine_fails_everything() {
    // None of the files exist at all, which is what a moved sysfs path looks
    // like. Every check must fail rather than pass by absence.
    let root = fixture("empty");
    for (id, _, absent) in wording() {
        let attr = find(&root, id);
        assert!(!attr.success, "{id} passed: {}", attr.evidence);
        assert_eq!(attr.result, absent, "{id}");
    }
    assert_eq!(report(&root).overall_level(), 0);
}

#[test]
fn off_is_not_missing() {
    // "Off" is a setting the reader can change; "not found" means the
    // machine did not boot via UEFI, or its kernel has no lockdown.
    let root = hardened("off");
    write(
        &root,
        "sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c",
        &[0x06, 0x00, 0x00, 0x00, 0x00],
    );
    write(
        &root,
        "sys/kernel/security/lockdown",
        b"[none] integrity confidentiality\n",
    );
    write(&root, "sys/class/tpm/tpm0/tpm_version_major", b"1\n");
    assert_eq!(find(&root, "SecureBoot").result, AttrResult::NotEnabled);
    assert_eq!(find(&root, "KernelLockdown").result, AttrResult::NotLocked);
    assert_eq!(find(&root, "Tpm20").result, AttrResult::NotSupported);
}

#[test]
fn one_basic_failure_is_level_zero() {
    let root = hardened("weakest-link");
    write(&root, "sys/class/tpm/tpm0/tpm_version_major", b"1\n");
    let passed = report(&root).attrs().iter().filter(|a| a.success).count();
    assert_eq!(passed, wording().len() - 1);
    assert_eq!(report(&root).overall_level(), 0);
}

#[test]
fn a_value_the_kernel_keeps_from_the_service_is_read_from_the_units_copy() {
    let root = hardened("copies");
    let knob = root.join("proc/sys/net/core/bpf_jit_harden");
    // There, and not readable: a folder is, whoever runs the test.
    fs::remove_file(&knob).unwrap();
    fs::create_dir(&knob).unwrap();
    let without = find(&root, "BpfJitHarden");
    assert!(!without.success);
    assert_eq!(without.result, AttrResult::Unknown);
    assert!(without.evidence.ends_with("cannot be read"));

    let copy = "run/losos-security/net.core.bpf_jit_harden";
    write(&root, copy, b"2\n");
    assert!(find(&root, "BpfJitHarden").success);
    // Off is off in the copy too.
    write(&root, copy, b"0\n");
    assert_eq!(find(&root, "BpfJitHarden").result, AttrResult::NotEnabled);
}
