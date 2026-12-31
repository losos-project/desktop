use super::*;

#[test]
fn every_system_has_a_name_of_its_own() {
    for system in System::all() {
        assert_eq!(System::named(system.key()), Some(system));
    }
    assert_eq!(System::named("Windows"), None);
}

#[test]
fn their_units_are_the_ones_nixos_makes() {
    let unit = |name: &str| Place::Unit(name.to_owned());
    assert_eq!(System::Fedora.place(), unit("linux-system@fedora.service"));
    assert_eq!(System::Tvos.place(), unit("apple-system@tvos.service"));
    let setup = System::Android.setup();
    assert_eq!(setup.as_deref(), Some("android-app-support-setup.service"));
    let setup = System::MacosArm64.setup();
    assert_eq!(
        setup.as_deref(),
        Some("apple-system-setup@macos-arm64.service")
    );
}
