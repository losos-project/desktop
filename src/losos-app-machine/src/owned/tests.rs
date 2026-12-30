use super::*;

#[test]
fn an_app_takes_its_own_names_and_none_of_the_desktops() {
    let text = "[Session Bus Policy]\nproton.vpn.app.gtk=own\norg.libreoffice.LibreOfficeIpc0=own\n\
        org.mpris.MediaPlayer2.vlc=own\norg.kdenlive.App.*=own\ncom.example.Talked=talk\n\
        org.kde.*=own\norg.*=own\norg.freedesktop.secrets=own\norg.gnome=own\n";
    let permissions = Permissions::new(text, vec![]);
    let owned: Vec<_> = permissions.owned().collect();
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
