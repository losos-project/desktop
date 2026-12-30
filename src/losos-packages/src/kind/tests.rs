use std::io::{Seek as _, Write as _};

use super::*;

/// A file with these contents, which has no name.
struct Sample(File);

impl Sample {
    fn new(bytes: &[u8]) -> Self {
        let path = std::env::temp_dir().join(format!(
            "losos-packages-{:?}-{}",
            std::thread::current().id(),
            std::process::id()
        ));
        let mut file = File::options()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(path).unwrap();
        file.write_all(bytes).unwrap();
        file.rewind().unwrap();
        Self(file)
    }

    fn kind(bytes: &[u8]) -> Kind {
        Kind::of(&Self::new(bytes).0).unwrap()
    }

    /// A Windows program's start: its processor, flags and subsystem.
    fn program(processor: u16, flags: u16, subsystem: u16) -> Vec<u8> {
        let mut bytes = vec![0; 0x80 + 96];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c] = 0x80;
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        bytes[0x84..0x86].copy_from_slice(&processor.to_le_bytes());
        bytes[0x96..0x98].copy_from_slice(&flags.to_le_bytes());
        bytes[0x80 + 92..0x80 + 94].copy_from_slice(&subsystem.to_le_bytes());
        bytes
    }

    /// A zip of empty files with these names.
    fn zip(names: &[&str]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut directory = Vec::new();
        for name in names {
            let length = u16::try_from(name.len()).unwrap().to_le_bytes();
            directory.extend(b"PK\x01\x02");
            directory.extend([0; 24]);
            directory.extend(length);
            directory.extend([0; 16]);
            directory.extend(name.as_bytes());
            bytes.extend(b"PK\x03\x04");
            bytes.extend([0; 22]);
            bytes.extend(length);
            bytes.extend([0; 2]);
            bytes.extend(name.as_bytes());
        }
        let number = |of: usize| u32::try_from(of).unwrap().to_le_bytes();
        let (start, size) = (number(bytes.len()), number(directory.len()));
        bytes.extend(directory);
        bytes.extend(b"PK\x05\x06");
        bytes.extend([0; 8]);
        bytes.extend(size);
        bytes.extend(start);
        bytes.extend([0; 2]);
        bytes
    }

    fn compound(class: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; 2048];
        bytes[..8].copy_from_slice(Kind::compound_marks().0);
        bytes[30] = 9;
        bytes[48] = 1;
        bytes[1024 + 80..1024 + 96].copy_from_slice(class);
        bytes
    }
}

#[test]
fn windows_programs_that_run_are_told_from_the_rest() {
    let kind =
        |processor, flags, subsystem| Sample::kind(&Sample::program(processor, flags, subsystem));
    assert_eq!(kind(0x8664, 0x22, 2), Kind::Exe);
    assert_eq!(kind(0x014c, 0x102, 3), Kind::Exe);
    assert_eq!(kind(0x8664, 0x2022, 2), Kind::NotRun(Program::Library));
    assert_eq!(kind(0xaa64, 0x22, 2), Kind::NotRun(Program::OtherProcessor));
    assert_eq!(kind(0x8664, 0x22, 10), Kind::NotRun(Program::NotForPeople));
    assert_eq!(
        Sample::kind(b"MZ and no more"),
        Kind::NotRun(Program::TooOld)
    );
}

#[test]
fn an_installer_is_told_from_a_document() {
    assert_eq!(
        Sample::kind(&Sample::compound(Kind::compound_marks().1)),
        Kind::Msi
    );
    assert_eq!(Sample::kind(&Sample::compound(&[7; 16])), Kind::Unknown);
}

#[test]
fn zips_are_told_apart_by_what_is_in_them() {
    let kind = |names: &[&str]| Sample::kind(&Sample::zip(names));
    assert_eq!(kind(&["classes.dex", "AndroidManifest.xml"]), Kind::Apk);
    assert_eq!(kind(&["AndroidManifest.xml", "classes.jar"]), Kind::Unknown);
    assert_eq!(kind(&["base.apk", "config.en.apk"]), Kind::ApkParts);
    assert_eq!(kind(&["Payload/", "Payload/A b.app/Info.plist"]), Kind::Ipa);
    assert_eq!(kind(&["AppxManifest.xml", "a.exe"]), Kind::Msix);
    assert_eq!(
        kind(&["AppxMetadata/AppxBundleManifest.xml"]),
        Kind::MsixBundle
    );
    assert_eq!(kind(&["Tidy.app/Contents/Info.plist"]), Kind::MacZip);
    assert_eq!(kind(&["Tidy 2/Tidy.app/Contents/Info.plist"]), Kind::MacZip);
    assert_eq!(kind(&["META-INF/MANIFEST.MF"]), Kind::Jar);
    assert_eq!(kind(&["letter.txt"]), Kind::Unknown);
    // Deep inside something else, it is not what the file is for.
    assert_eq!(kind(&["a/b/X.app/Contents/Info.plist"]), Kind::Unknown);
}

#[test]
fn an_app_for_apple_tv_says_so_in_what_describes_it() {
    let name = "Payload/A.app/Info.plist";
    let kind = |method: u8, content: &[u8]| {
        let length = u32::try_from(content.len()).unwrap().to_le_bytes();
        let mut whole = Sample::zip(&[name]);
        let start = 30 + name.len();
        whole.splice(start..start, content.iter().copied());
        let directory = start + content.len();
        whole[directory + 10] = method;
        whole[directory + 20..directory + 24].copy_from_slice(&length);
        let end = whole.len() - 6;
        let at = u32::try_from(directory).unwrap().to_le_bytes();
        whole[end..end + 4].copy_from_slice(&at);
        Sample::kind(&whole)
    };
    let about = b"<key>CFBundleSupportedPlatforms</key><string>AppleTVOS</string>";
    let packed = miniz_oxide::deflate::compress_to_vec(about, 6);
    assert_eq!(kind(0, about), Kind::TvApp);
    assert_eq!(kind(8, &packed), Kind::TvApp);
    assert_eq!(kind(0, b"iPhoneOS"), Kind::Ipa);
    // Broken, and packed in another way.
    assert_eq!(kind(8, about), Kind::Ipa);
    assert_eq!(kind(14, about), Kind::Ipa);
}

#[test]
fn a_broken_zip_is_nothing() {
    let whole = Sample::zip(&["AndroidManifest.xml"]);
    for length in 0..whole.len() {
        assert_eq!(Sample::kind(&whole[..length]), Kind::Unknown);
    }
    let mut far = whole;
    let start = far.len() - 6;
    far[start..start + 4].copy_from_slice(&[0xf0; 4]);
    assert_eq!(Sample::kind(&far), Kind::Unknown);
}

#[test]
fn the_others_have_a_mark_at_the_start_or_the_end() {
    let mut image = vec![0; 2048];
    image[1536..1540].copy_from_slice(b"koly");
    assert_eq!(Sample::kind(&image), Kind::Dmg);
    assert_eq!(Sample::kind(b"xar!\0\x1c"), Kind::Pkg);
    assert_eq!(Sample::kind(b"flatpak\0\x01\0\x89\xe5"), Kind::Flatpak);
    assert_eq!(
        Sample::kind(b"# a comment\n\n[Flatpak Ref]\nName=org.x.Y\n"),
        Kind::FlatpakRef
    );
    assert_eq!(Sample::kind(b"!<arch>\ndebian-binary   1"), Kind::Deb);
    assert_eq!(Sample::kind(b"\xed\xab\xee\xdb\x03"), Kind::Rpm);
    assert_eq!(Sample::kind(b"\x7fELF\x02\x01\x01\0AI\x02"), Kind::AppImage);
    assert_eq!(Sample::kind(b"\x7fELF\x02\x01\x01\0\0"), Kind::LinuxProgram);
    assert_eq!(Sample::kind(b""), Kind::Unknown);
}
