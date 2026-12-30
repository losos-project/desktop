use super::*;

fn limits(text: &str) -> Vec<String> {
    Permissions::new(text, false).limits()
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
    let given = |no_card| {
        let limits = Permissions::new("[Context]\n", no_card).limits();
        limits.contains(&"--device=dri".into())
    };
    assert!(given(false));
    assert!(!given(true));
}
