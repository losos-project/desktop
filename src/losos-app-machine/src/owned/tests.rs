use super::*;

#[test]
fn an_app_takes_its_own_names_and_none_of_the_desktops() {
    let text = "[Session Bus Policy]\nproton.vpn.app.gtk=own\norg.libreoffice.LibreOfficeIpc0=own\n\
        org.mpris.MediaPlayer2.vlc=own\norg.kdenlive.App.*=own\ncom.example.Talked=talk\n\
        org.kde.*=own\norg.*=own\norg.freedesktop.secrets=own\norg.gnome=own\n";
    let permissions = Permissions::new(text, vec![]);
    let app = AppId::parse("com.example.App").unwrap();
    let owned: Vec<_> = permissions.owned(&app).collect();
    assert_eq!(
        owned,
        [
            "proton.vpn.app.gtk",
            "org.libreoffice.LibreOfficeIpc0",
            "org.mpris.MediaPlayer2.vlc",
            "org.kdenlive.App.*",
        ]
    );
}

#[test]
fn a_gnome_name_is_an_apps_if_it_is_called_that_and_no_service_is() {
    let owned = |app: &str, name: &str| {
        let text = format!("[Session Bus Policy]\n{name}=own\n");
        let app = AppId::parse(app).unwrap();
        Permissions::new(text, vec![]).owned(&app).next().is_some()
    };
    assert!(owned("org.gnome.gThumb", "org.gnome.gthumb"));
    assert!(owned("org.bleachbit.BleachBit", "org.gnome.Bleachbit"));
    let reader = "io.github.manisandro.gImageReader";
    assert!(owned(reader, "org.gnome.gimagereader.*"));
    for (app, name) in [
        ("org.bleachbit.BleachBit", "org.gnome.gthumb"),
        ("org.bleachbit.BleachBit", "org.gnome.*"),
        ("org.bleachbit.BleachBit", "org.gnome.Bleachbit.Other.*"),
        ("org.bleachbit.BleachBit", "org.freedesktop.BleachBit"),
        ("com.example.Shell", "org.gnome.Shell"),
        ("com.example.shell", "org.gnome.Shell"),
        ("com.example.Shell", "org.gnome.Shell.*"),
        ("com.example.Evolution", "org.gnome.evolution.*"),
        ("com.example.Keyring", "org.gnome.keyring"),
        ("com.example.ScreenSaver", "org.gnome.ScreenSaver"),
    ] {
        assert!(!owned(app, name), "{app} {name}");
    }
}
