use super::*;

#[test]
fn a_system_s_app_is_told_from_one_of_this_desktop() {
    let text = "[Desktop Entry]\nType=Application\nName=Word\nIcon=windows.Word\n\
                Exec=losos-router in windows Word %f\nMimeType=application/msword;text/rtf;\n\
                X-App-Windows-Guest=Windows\n[Desktop Action a]\nName=Other\n";
    let word = Entry::parse("windows.Word.desktop", text).unwrap();
    assert_eq!((word.name(), word.icon()), ("Word", "windows.Word"));
    assert_eq!(word.system(), Some(System::Windows));
    assert!(word.opens("text/rtf") && !word.opens("text/plain"));
    let own = text.replace("X-App-Windows-Guest", "X-Other");
    let own = Entry::parse("windows.Word.desktop", &own).unwrap();
    assert_eq!(own.system(), None);
}

#[test]
fn hidden_entries_are_none() {
    let text = "[Desktop Entry]\nType=Application\nName=A\nExec=a\nHidden=true\n";
    assert_eq!(Entry::parse("a.desktop", text), None);
}
