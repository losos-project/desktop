//! The menus and the commands their items stand for.

use super::commands::{command, ADDRESS};
use super::menus::menus;
use super::palette::palette_data;
use danube_shared::{CanGo, Command, ExtCommand, ExtensionInfo, Tab};

#[test]
fn items_round_trip() {
    let tabs = vec![Tab {
        id: 4,
        title: "Example".into(),
        uri: "http://example.com/".into(),
        can_go: CanGo {
            back: true,
            forward: false,
        },
        ..Tab::default()
    }];
    let menus = menus(&tabs, Some(4), 3, &[]);
    // Page: the address, security and blocking as disabled lines, then
    // the actions.
    assert_eq!(menus[0]["title"], "Page");
    assert_eq!(menus[0]["entries"][0]["label"], "http://example.com/");
    assert_eq!(menus[0]["entries"][0]["enabled"], false);
    assert_eq!(menus[0]["entries"][1]["label"], "Not secure");
    assert_eq!(
        menus[0]["entries"][2]["label"],
        "Ad blocking: 3 filter sets"
    );
    assert_eq!(menus[0]["entries"][4]["id"], ADDRESS);
    assert_eq!(menus[0]["entries"][5]["id"], "danube.copy");
    assert_eq!(menus[1]["entries"][2]["id"], "danube.tab.4");
    assert_eq!(menus[1]["entries"][4]["id"], "danube.next");
    assert_eq!(menus[1]["entries"][4]["enabled"], false);
    assert_eq!(menus[2]["entries"][0]["enabled"], true);
    assert_eq!(menus[2]["entries"][3]["enabled"], false, "nothing loads");
    assert_eq!(menus[3]["entries"][0]["label"], "Close Example");
    assert!(command(ADDRESS, &tabs, Some(4), &[]).is_none());
    assert!(command("danube.info.address", &tabs, Some(4), &[]).is_none());
    assert!(matches!(
        command("danube.copy", &tabs, Some(4), &[]),
        Some(Command::CopyAddress(4))
    ));
    let empty = super::menus::menus(&[], None, 0, &[]);
    assert_eq!(empty[0]["entries"][0]["label"], "New tab");
    assert_eq!(
        empty[0]["entries"][1]["label"],
        "No filter lists compiled yet"
    );
    assert!(matches!(
        command("danube.close.4", &tabs, None, &[]),
        Some(Command::Close(4))
    ));
    assert!(matches!(
        command("danube.back", &tabs, Some(4), &[]),
        Some(Command::Back(4))
    ));
    assert!(command("danube.back", &tabs, None, &[]).is_none());
    assert!(command("other.tab.4", &tabs, None, &[]).is_none());
    assert!(command("danube.next", &tabs, Some(4), &[]).is_none());
    let two = vec![
        Tab {
            id: 4,
            ..Tab::default()
        },
        Tab {
            id: 7,
            ..Tab::default()
        },
    ];
    assert!(matches!(
        command("danube.next", &two, Some(7), &[]),
        Some(Command::Activate(4))
    ));
    assert!(matches!(
        command("danube.previous", &two, Some(4), &[]),
        Some(Command::Activate(7))
    ));
}

#[test]
fn extensions_have_a_menu() {
    let ext = vec![ExtensionInfo {
        id: "abc".into(),
        name: "Bitwarden".into(),
        enabled: true,
        title: "Bitwarden (3)".into(),
        options: true,
        commands: vec![danube_shared::Shortcut {
            name: "_execute_action".into(),
            key: Some("Ctrl+Shift+U".into()),
        }],
    }];
    let menus = menus(&[], None, 0, &ext);
    let entries = &menus[4]["entries"];
    assert_eq!(menus[4]["title"], "Extensions");
    assert_eq!(entries[0]["label"], "Bitwarden (3)");
    assert_eq!(entries[0]["shortcut"], "Ctrl+Shift+U");
    assert_eq!(entries[1]["label"], "Bitwarden Options");
    assert_eq!(entries[2]["label"], "Disable Bitwarden");
    assert!(matches!(
        command("danube.ext.abc", &[], None, &ext),
        Some(Command::Extensions(ExtCommand::Action(id))) if id == "abc"
    ));
    assert!(matches!(
        command("danube.exttoggle.abc", &[], None, &ext),
        Some(Command::Extensions(ExtCommand::Enable(id, false))) if id == "abc"
    ));
    let data = palette_data(&[], None, &ext);
    assert_eq!(data["extensions"][0]["name"], "Bitwarden");
    assert_eq!(data["extensions"][0]["options"], true);
}
