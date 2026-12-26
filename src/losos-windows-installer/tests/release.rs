//! Which release a manifest names, and where an index says its files are.
use std::cmp::Ordering;

use losos_windows_installer::release::{Arch, X86_64, index_urls, newest, parse_sums, version_cmp};

const SUMS: &str = "\
308bb638e2b5f1fa27708af961a98dae6efcf046516142ea74ce558897700738  losos-desktop_20261007.102859_usr-x86-64-verity_80afbdea-1680-4d3e-322a-5f743f301a68.raw.xz
3e8ae9620f682110327a9770aa49a15e7d21fd521c8f1a2f380b9147d144b88d  losos-desktop_20261007.102859_usr-x86-64_a28067f9-25ea-dd94-670f-df04370bfc83.raw.xz
08863411434e65d44e67e2b9c885df6d27f6acaebb6a5f13ec31624fbb32ad36  losos-desktop_20261007.102859_x86_64-installer.iso
0293e6dae5c95a29b48b8b7f79d3ceadea07d9b4b4b92e4ab9b7c5f72cb3905c  losos-desktop_20261007.102859_x86_64.efi
1111111111111111111111111111111111111111111111111111111111111111  losos-desktop_20261006.090000_x86_64.efi
2222222222222222222222222222222222222222222222222222222222222222  losos-desktop_20261006.090000_usr-x86-64_a28067f9-25ea-dd94-670f-df04370bfc84.raw.xz
3333333333333333333333333333333333333333333333333333333333333333  losos-desktop_20261006.090000_usr-x86-64-verity_80afbdea-1680-4d3e-322a-5f743f301a69.raw.xz
4444444444444444444444444444444444444444444444444444444444444444  losos-desktop_20261008.000000_x86_64.efi
";

#[test]
fn picks_the_newest_complete_release() {
    let arch = Arch::named("x86_64").unwrap();
    let release = newest(SUMS, "losos-desktop", &arch).unwrap();
    // 20261008 has a UKI and no /usr, so it is not a release.
    assert_eq!(release.version, "20261007.102859");
    assert_eq!(release.uki.name, "losos-desktop_20261007.102859_x86_64.efi");
    assert_eq!(
        release.usr.uuid.to_string(),
        "a28067f9-25ea-dd94-670f-df04370bfc83"
    );
    assert_eq!(
        release.verity.uuid.to_string(),
        "80afbdea-1680-4d3e-322a-5f743f301a68"
    );
    assert_eq!(
        release.label("losos-desktop"),
        "losos-desktop_20261007.102859"
    );
    assert_eq!(
        release.uki_name("losos-desktop"),
        "losos-desktop_20261007.102859.efi"
    );
}

#[test]
fn refuses_a_manifest_without_this_architecture() {
    let other = SUMS.replace("x86_64", "riscv64");
    assert!(newest(&other, "losos-desktop", &X86_64).is_err());
}

#[test]
fn orders_versions_like_sysupdate() {
    assert_eq!(
        version_cmp("20261007.102859", "20261006.235959"),
        Ordering::Greater
    );
    assert_eq!(version_cmp("9.1", "10.0"), Ordering::Less);
    assert_eq!(version_cmp("1.2", "1.2"), Ordering::Equal);
    assert_eq!(version_cmp("1.2.1", "1.2"), Ordering::Greater);
    assert_eq!(version_cmp("01", "1"), Ordering::Equal);
}

#[test]
fn reads_both_sha256sum_forms() {
    let text = format!(
        "{}  a b\n{} *c\nnot a line\n",
        "0".repeat(64),
        "f".repeat(64)
    );
    assert_eq!(
        parse_sums(&text),
        vec![
            ("0".repeat(64), "a b".to_owned()),
            ("f".repeat(64), "c".to_owned())
        ]
    );
}

#[test]
fn index_names_a_file_by_its_parts() {
    let index = "\
SHA256SUMS 10 https://x/SHA256SUMS-x86_64
os_1_usr.raw.xz 107 https://x/os_1_usr.raw.xz.part-00 https://x/os_1_usr.raw.xz.part-01
os_1.efi 5 https://x/os_1.efi
";
    assert_eq!(
        index_urls(index, "SHA256SUMS"),
        Some(vec!["https://x/SHA256SUMS-x86_64"])
    );
    assert_eq!(
        index_urls(index, "os_1_usr.raw.xz"),
        Some(vec![
            "https://x/os_1_usr.raw.xz.part-00",
            "https://x/os_1_usr.raw.xz.part-01"
        ])
    );
    // A prefix of a name is not the name.
    assert_eq!(index_urls(index, "os_1"), None);
    assert_eq!(index_urls(index, "missing"), None);
}
