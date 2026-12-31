use super::*;

#[test]
fn an_installer_comes_with_what_it_needs() {
    let home = std::env::temp_dir().join(format!("losos-packages-beside-{}", std::process::id()));
    let office = home.join("Documents/Office 2019");
    fs::create_dir_all(&office).unwrap();
    fs::create_dir_all(home.join("Downloads")).unwrap();
    let of = |file: &Path| Beside::of(file, &home, "");

    let setup = office.join("setup.exe");
    fs::write(&setup, "").unwrap();
    assert_eq!(of(&setup), Beside::Nothing, "alone in its folder");
    fs::write(office.join("office.cab"), "").unwrap();
    let there = r"\\host.lan\Data\Documents\Office 2019\setup.exe";
    assert_eq!(of(&setup), Beside::Shared(there.to_owned()));

    fs::write(home.join("Downloads/a.exe"), "").unwrap();
    fs::write(home.join("Downloads/b.exe"), "").unwrap();
    assert_eq!(of(&home.join("Downloads/a.exe")), Beside::Nothing);
    assert_eq!(of(&home.join("a.exe")), Beside::Nothing);
    assert_eq!(of(Path::new("/tmp/a.exe")), Beside::Nothing);
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_disc_goes_whole_and_a_stick_does_not() {
    let mounts = "sys-files /run/media/ann/OFFICE\\0402019 fuse.losos-files ro,user_id=0 0 0\n\
                  sys-files /run/media/ann/STICK fuse.losos-files rw,user_id=0 0 0\n";
    let of = |file: &str| Beside::of(Path::new(file), Path::new("/home/ann"), mounts);
    let folder = |folder: &str, program: &str| Beside::Folder {
        folder: folder.into(),
        program: program.to_owned(),
    };
    let disc = "/run/media/ann/OFFICE 2019";
    assert_eq!(of(&format!("{disc}/setup.exe")), folder(disc, "setup.exe"));
    let inner = of(&format!("{disc}/office/setup64.exe"));
    assert_eq!(inner, folder(disc, r"office\setup64.exe"));
    assert_eq!(of("/run/media/ann/STICK/a.exe"), Beside::Nothing);
    let game = of("/run/media/ann/STICK/game/a.exe");
    assert_eq!(game, folder("/run/media/ann/STICK/game", "a.exe"));
}
