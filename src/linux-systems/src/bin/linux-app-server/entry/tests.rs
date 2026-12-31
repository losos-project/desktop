use super::*;

#[test]
fn an_app_is_what_its_entry_says_before_its_actions() {
    let text = "# A comment\n[Desktop Entry]\nType=Application\nName=Text Editor\n\
                Name[sk]=Textový editor\nExec=gnome-text-editor %U\nIcon=org.gnome.TextEditor\n\
                MimeType=text/plain;text/markdown;\n\
                [Desktop Action new-window]\nName=New Window\nExec=other\n";
    let entry = Entry::parse(text, |_| true).unwrap();
    assert_eq!(entry.name(), "Text Editor");
    assert_eq!(entry.words(None), ["gnome-text-editor"]);
    assert_eq!(entry.icon(), Some("org.gnome.TextEditor"));
    assert_eq!(entry.opens(), ["text/plain", "text/markdown"]);
    assert_eq!(entry.folder(), None);
}

#[test]
fn some_entries_are_not_for_people() {
    let base = "[Desktop Entry]\nType=Application\nName=App\nExec=app\n";
    assert!(Entry::parse(base, |_| true).is_some());
    for line in [
        "NoDisplay=true",
        "Hidden=true",
        "Terminal=true",
        "OnlyShowIn=GNOME;",
        "TryExec=gone",
    ] {
        let text = format!("{base}{line}\n");
        assert_eq!(Entry::parse(&text, |_| false), None, "{line}");
    }
    assert_eq!(Entry::parse("[Desktop Entry]\nType=Link\n", |_| true), None);
}

#[test]
fn folders_are_part_of_an_id() {
    let folder = Path::new("/usr/share/applications");
    let id = |file: &str| Entry::id(folder, &folder.join(file));
    assert_eq!(
        id("org.gimp.GIMP.desktop").as_deref(),
        Some("org.gimp.GIMP")
    );
    assert_eq!(id("kde/okular.desktop").as_deref(), Some("kde-okular"));
}

#[test]
fn escapes_are_undone() {
    assert_eq!(Entry::unescape(r"a\sb\\c\nd"), "a b\\c\nd");
}
