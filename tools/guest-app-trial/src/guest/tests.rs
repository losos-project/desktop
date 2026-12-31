use super::{Own, windows::Windows};

#[test]
fn a_windows_line_has_a_process_and_a_title() {
    let own = Own::read("412\tUntitled - paint.net \r").expect("a window");
    assert_eq!((own.process(), own.title()), (412, "Untitled - paint.net"));
    let untitled = Own::read("9\t").expect("a window");
    assert_eq!((untitled.process(), untitled.title()), (9, ""));
    assert_eq!(Own::read("nothing"), None);
}

#[test]
fn wingets_table_has_the_version() {
    let table = "Name             Id           Version Available Source\n\
                 -----------------------------------------------------\n\
                 VLC media player VideoLAN.VLC 3.0.23  3.0.24    winget";
    let version = Windows::version(table, "VideoLAN.VLC");
    assert_eq!(version.as_deref(), Some("3.0.23"));
    assert_eq!(Windows::version(table, "VideoLAN"), None);
}
