use super::*;

#[test]
fn a_name_cannot_hide_what_it_is() {
    // Shown as `invoiceexe.pdf` where the direction of writing turns around.
    let name = Name::new("invoice\u{202e}fdp.exe");
    assert_eq!(name.as_str(), "invoicefdp.exe");
    assert_eq!(Name::new("a\n<b>\"$(x)\".msi").as_str(), "ab(x).msi");
    assert_eq!(Name::new("--open").as_str(), "open");
    assert_eq!(Name::new("..").as_str(), "package");
    assert_eq!(
        Name::new("Účtovníctvo 2026.exe").as_str(),
        "Účtovníctvo 2026.exe"
    );
}

#[test]
fn a_long_name_keeps_its_ending() {
    let name = Name::new(&format!("{}.pdf.exe", "a".repeat(300)));
    assert_eq!(name.as_str().chars().count(), 61);
    assert!(name.as_str().ends_with(".pdf.exe"));
    assert!(name.for_guest(Kind::Exe).is_ascii());
}

#[test]
fn a_guest_gets_the_ending_it_opens_it_by() {
    let named = |name: &str, kind| Name::new(name).for_guest(kind);
    assert_eq!(named("setup", Kind::Exe), "setup.exe");
    assert_eq!(named("Setup.EXE", Kind::Exe), "Setup.EXE");
    assert_eq!(named("photo.jpg", Kind::Exe), "photo.jpg.exe");
    assert_eq!(named("game.appx", Kind::Msix), "game.appx");
}
