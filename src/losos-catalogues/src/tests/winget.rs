use crate::winget::{manifest::Manifest, versions::Versions};

struct Packed(Vec<u8>);

impl Packed {
    /// A list of two versions, deflated.
    fn deflated() -> &'static str {
        "2b0eb35230e42a73b1e2d25528b3525032d23350e25250280ab052c84dcccb4c4b2d2e29d6\
         4fd44fd2ab4ccccd014a141b999a79582924262543351862d79088a62125358d0b00"
    }

    /// As compress.exe writes it: a header, and one block with its length.
    fn list() -> Self {
        let hex = Self::deflated().as_bytes().chunks(2);
        let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16);
        let mut block = b"CK".to_vec();
        block.extend(hex.map(|pair| byte(pair).unwrap()));
        let mut packed = vec![0; 24];
        packed.extend(u32::try_from(block.len()).unwrap().to_le_bytes());
        packed.extend(block);
        Self(packed)
    }
}

#[test]
fn the_first_version_is_the_newest() {
    let newest = Versions::newest(&Packed::list().0).unwrap();
    assert_eq!(newest.path(), "manifests/a/b.yaml");
    assert_eq!(newest.sha256(), "abc");
}

#[test]
fn a_list_that_is_cut_off_is_no_list() {
    let packed = Packed::list().0;
    for end in [0, 23, 26, 40, packed.len() - 1] {
        assert!(Versions::unpacked(&packed[..end]).is_err(), "{end}");
    }
}

#[test]
fn a_computers_own_installer_is_taken() {
    let sha = "ab".repeat(32);
    let yaml = format!(
        "PackageName: A\nInstallerType: nullsoft\nInstallers:\n\
         - {{Architecture: arm64, InstallerUrl: https://a/arm, InstallerSha256: {sha}}}\n\
         - {{Architecture: x86, InstallerUrl: https://a/32, InstallerSha256: {sha}}}\n\
         - {{Architecture: x64, InstallerType: zip, InstallerUrl: https://a/zip, InstallerSha256: {sha}}}\n\
         - {{Architecture: x64, InstallerUrl: https://a/64, InstallerSha256: {sha}}}\n"
    );
    let part = Manifest::read(yaml.as_bytes()).unwrap().part("A.A");
    assert_eq!(part.unwrap().url(), "https://a/64");
}

#[test]
fn an_installer_without_a_digest_is_refused() {
    let yaml = b"Installers:\n- {Architecture: x64, InstallerUrl: https://a/64}\n";
    assert!(Manifest::read(yaml).unwrap().part("A.A").is_err());
}
