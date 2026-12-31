use super::*;

#[test]
fn an_archive_is_for_the_system_of_its_packages() {
    let of = |names: &[&str]| Holds::archive(names.iter().copied());
    let system = |system| Holds::For(system);
    assert_eq!(
        of(&["tool-1.2/setup.exe", "tool-1.2/data.cab"]),
        system(System::Windows)
    );
    assert_eq!(
        of(&["./Tool.app/Contents/Info.plist"]),
        system(System::Macos)
    );
    assert_eq!(of(&["a/Tool.app/Contents/MacOS/x"]), system(System::Macos));
    assert_eq!(
        of(&["README", "tool_1.2_amd64.DEB"]),
        system(System::Ubuntu)
    );
    assert_eq!(of(&["tool.exe", "tool.rpm"]), system(System::Fedora));
    // A project's sources may have a program somewhere in them.
    assert_eq!(
        of(&["src/tests/data/tiny.exe", "src/main.rs"]),
        Holds::Nothing
    );
    assert_eq!(
        of(&["word/document.xml", "[Content_Types].xml"]),
        Holds::Nothing
    );
}

#[test]
fn a_disc_that_starts_a_pc_is_no_installer() {
    let of = |names: &[&str]| {
        let names: Vec<_> = names.iter().map(|name| (*name).to_owned()).collect();
        Holds::disc(&names)
    };
    let office = ["autorun.inf", "Office/", "Office/Data/", "Setup.exe"];
    assert_eq!(of(&office), Holds::For(System::Windows));
    assert_eq!(
        of(&["setup.exe", "bootmgr", "efi/", "sources/"]),
        Holds::WholeSystem
    );
    assert_eq!(of(&["EFI/", "casper/", "install/"]), Holds::WholeSystem);
    assert_eq!(of(&["DCIM/", "DCIM/1.jpg"]), Holds::Nothing);
}
