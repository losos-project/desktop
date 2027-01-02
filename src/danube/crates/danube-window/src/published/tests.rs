use super::*;

#[test]
fn the_folder_for_sandboxed_apps_comes_first() {
    let places = Folder::places(Path::new("/run/user/1000"), "theme.json");
    assert_eq!(
        places[0],
        Path::new("/run/user/1000/derisk-apps/theme.json")
    );
    assert_eq!(places[1], Path::new("/run/user/1000/derisk/theme.json"));
}
