use super::*;

#[test]
fn sizes_are_read_as_flatpak_prints_them() {
    assert_eq!(Entry::size("685.2\u{a0}MB"), Some(685_200_000));
    assert_eq!(Entry::size("1.2 GB"), Some(1_200_000_000));
    assert_eq!(Entry::size("512 bytes"), Some(512));
    assert_eq!(Entry::size("many"), None);
}

#[test]
fn a_line_is_an_app() {
    let line = "app/io.mpv.Mpv/x86_64/stable\tab12\torg.freedesktop.Platform/x86_64/26.08\t21.5 MB";
    let entry = Entry::parse("flathub", line).unwrap();
    assert_eq!((entry.id(), entry.bytes), ("io.mpv.Mpv", 21_500_000));
    assert!(Entry::parse("flathub", "half a line").is_err());
}
