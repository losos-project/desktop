use super::*;

fn limits(text: &str) -> Vec<String> {
    Permissions::new(text, vec![]).limits()
}

#[test]
fn only_the_desktops_services_are_left_of_the_bus() {
    let limits = limits(
        "[Session Bus Policy]\norg.freedesktop.Flatpak=talk\norg.freedesktop.Notifications=talk\norg.kde.*=own\norg.mpris.MediaPlayer2.vlc=own\n\n[System Bus Policy]\norg.freedesktop.UDisks2=talk\n",
    );
    let names: Vec<_> = limits.iter().filter(|l| l.contains("talk-name")).collect();
    assert_eq!(
        names,
        [
            "--no-talk-name=org.freedesktop.Flatpak",
            "--no-talk-name=org.kde.*",
            "--system-no-talk-name=org.freedesktop.UDisks2"
        ]
    );
}

#[test]
fn an_app_gets_the_card_and_no_other_device() {
    let all = limits("[Context]\ndevices=all;\n");
    let taken = all.iter().position(|limit| limit == "--nodevice=all");
    let given = all.iter().position(|limit| limit == "--device=dri");
    assert!(taken.unwrap() < given.unwrap());
    let after = |change: &str| {
        let limits = Permissions::new("[Context]\n", changes(change)).limits();
        limits.contains(&"--device=dri".into())
    };
    assert!(after("devices=!kvm;"));
    assert!(!after("devices=!kvm;!dri;"));
}

#[test]
fn an_app_has_what_the_person_gives_it() {
    let app = "[Context]\ndevices=input;\nfeatures=devel;\n\n[System Bus Policy]\norg.freedesktop.login1=talk\norg.freedesktop.UDisks2=talk\n";
    let has = |change, limit: &str| {
        let limits = Permissions::new(app, changes(change)).limits();
        !limits.contains(&limit.into())
    };
    let (devel, login) = (
        "--disallow=devel",
        "--system-no-talk-name=org.freedesktop.login1",
    );
    assert!(!has("features=!devel;", devel) && !has("", login));
    assert!(has("features=devel;", devel) && !has("features=devel;", "--nodevice=input"));
    let allowed = "[System Bus Policy]\norg.freedesktop.login1=talk\norg.freedesktop.UDisks2=none";
    assert!(has(allowed, login));
    assert!(!has(
        allowed,
        "--system-no-talk-name=org.freedesktop.UDisks2"
    ));
}

fn changes(change: &str) -> Vec<Permissions> {
    vec![Permissions::new(format!("[Context]\n{change}\n"), vec![])]
}
