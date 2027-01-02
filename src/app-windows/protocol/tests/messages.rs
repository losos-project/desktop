//! Messages encoded and read back, and lengths that are refused.

use app_windows_protocol::*;

fn round_trip(m: &Message) {
    let bytes = m.encode();
    let back = read(&mut &bytes[..]).unwrap();
    assert_eq!(&back, m);
}

#[test]
fn every_kind_round_trips() {
    round_trip(&Message::Hello(Hello { version: VERSION }));
    round_trip(&Message::Welcome(Welcome {
        version: VERSION,
        name: "Mac".into(),
        system: "macOS 15.1".into(),
        missing: vec!["Screen Recording".into()],
        encoder: "hardware".into(),
    }));
    round_trip(&Message::ListApps);
    round_trip(&Message::Watch);
    round_trip(&Message::Apps(vec![AppInfo {
        id: "com.apple.TextEdit".into(),
        name: "TextEdit".into(),
        icon: None,
        opens: vec![".rtf".into()],
    }]));
    round_trip(&Message::Launch(
        Launch::new("com.apple.TextEdit", Some("/Users/admin/notes.rtf")).with_windows_at(7),
    ));
    round_trip(&Message::Files);
    round_trip(&Message::WindowOpened(WindowInfo {
        window: 7,
        app: "com.apple.TextEdit".into(),
        title: "Untitled".into(),
        x: 10.0,
        y: 20.5,
        width: 600.0,
        height: 400.0,
        scale: 2.0,
        kind: WindowKind::Popup,
        parent: Some(3),
    }));
    let game = r#"{"window":1,"app":"g","title":"","x":0,"y":0,"width":1,"height":1,"scale":1,"kind":"fullscreen"}"#;
    let game: WindowInfo = serde_json::from_str(game).unwrap();
    assert!(game.kind.is_window() && game.kind != WindowKind::Normal);
    round_trip(&Message::WindowChanged(game));
    round_trip(&Message::Video(Video {
        window: 7,
        width: 1200,
        height: 800,
        keyframe: true,
        micros: 1 << 40,
        data: vec![0, 0, 0, 1, 0x67],
    }));
    round_trip(&Message::FileStart(FileStart {
        file: 1,
        name: "Rectangle.dmg".into(),
        size: 3 << 20,
        open: true,
    }));
    round_trip(&Message::FileData(FileData {
        file: 1,
        data: vec![0x78, 0x01, 0x73],
    }));
    round_trip(&Message::FileEnd(FileRef { file: 1 }));
    round_trip(&Message::FileSaved(FileSaved {
        file: 1,
        path: "/Users/admin/Downloads/Rectangle.dmg".into(),
        opened: true,
    }));
    round_trip(&Message::Key(Key {
        window: 7,
        code: 30,
        pressed: true,
        modifiers: modifiers::SUPER,
        text: Some("a".into()),
    }));
    round_trip(&Message::Menus(Menus {
        window: 7,
        menus: vec![Menu {
            title: "File".into(),
            entries: vec![
                MenuEntry::Item {
                    id: "0/1".into(),
                    label: "New".into(),
                    shortcut: Some("Cmd+N".into()),
                    enabled: true,
                },
                MenuEntry::Separator,
                MenuEntry::Submenu {
                    label: "Open Recent".into(),
                    entries: vec![],
                },
            ],
        }],
    }));
    round_trip(&Message::Clipboard(Clipboard {
        text: "héllo".into(),
    }));
}

#[test]
fn menus_are_derisks_shape() {
    let entry = MenuEntry::Item {
        id: "1".into(),
        label: "Quit".into(),
        shortcut: None,
        enabled: false,
    };
    assert_eq!(
        serde_json::to_value(&entry).unwrap(),
        serde_json::json!({"kind": "item", "id": "1", "label": "Quit", "enabled": false})
    );
}

#[test]
fn refuses_nonsense_lengths() {
    assert!(read(&mut &[0u8, 0, 0, 0][..]).is_err());
    assert!(read(&mut &u32::MAX.to_le_bytes()[..]).is_err());
    assert!(read(&mut &[2u8, 0, 0, 0, 0x7f, 0][..]).is_err());
}
