use super::*;

#[test]
fn only_derisks_apps_are_looked_up() {
    let folder = |app| Own::folder(&AppId::parse(app).unwrap());
    assert!(folder("org.derisk.settings").is_some());
    assert!(folder("org.gimp.GIMP").is_none());
    assert!(folder("org.deriskier.settings").is_none());
}
