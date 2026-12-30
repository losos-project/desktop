use super::*;

#[test]
fn the_card_is_taken_from_one_app_or_from_all() {
    let folder = tempfile::tempdir().unwrap();
    let [first, second] = ["first", "second"].map(|name| folder.path().join(name));
    std::fs::create_dir(&second).unwrap();
    let overrides = Overrides([first.clone(), first, second.clone()]);
    let [gimp, other] = ["org.gimp.GIMP", "org.gnome.Loupe"].map(|a| AppId::parse(a).unwrap());
    let graphics = |app| Permissions::new("", overrides.about(app)).graphics();
    assert!(graphics(&gimp));
    std::fs::write(
        second.join("org.gimp.GIMP"),
        "[Context]\ndevices=!kvm;!dri;\n",
    )
    .unwrap();
    assert!(!graphics(&gimp));
    assert!(graphics(&other));
    std::fs::write(second.join("global"), "[Context]\ndevices=!dri;\n").unwrap();
    assert!(!graphics(&other));
}
