use super::*;

#[test]
fn reads_what_flatpak_prints() {
    let text = "[Context]\nshared=network;ipc;\nsockets=wayland;pulseaudio;\ndevices=dri;\n\n[Session Bus Policy]\norg.freedesktop.Notifications=talk\norg.freedesktop.Flatpak=talk\norg.kde.StatusNotifierWatcher=none\n";
    let permissions = Permissions::new(text, vec![]);
    assert!(permissions.network());
    assert!(permissions.sound());
    assert!(permissions.graphics());
    let services: Vec<_> = permissions.services().collect();
    assert_eq!(services, ["org.freedesktop.Notifications"]);
}

#[test]
fn x11_is_for_apps_that_use_it() {
    let of = |sockets| Permissions::new(format!("[Context]\nsockets={sockets}\n"), vec![]);
    assert!(of("x11;wayland;").x11());
    assert!(of("fallback-x11;").x11());
    assert!(!of("wayland;fallback-x11;").x11());
}

#[test]
fn a_machine_is_what_the_person_asks_for() {
    let of = |value| {
        Permissions::new(
            format!("[Context]\n\n[Environment]\nLOSOS_APP_MACHINE={value}\n"),
            vec![],
        )
    };
    assert!(of("1").machine());
    assert!(!of("0").machine());
    assert!(!of("1").x11());
}

#[test]
fn nothing_is_given_that_is_not_listed() {
    let permissions = Permissions::new(
        "[Context]\nshared=ipc;\n[Other]\nsockets=pulseaudio;\n",
        vec![],
    );
    assert!(!permissions.network());
    assert!(!permissions.sound());
    assert_eq!(permissions.services().count(), 0);
}
