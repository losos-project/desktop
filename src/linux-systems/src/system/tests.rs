use super::System;

#[test]
fn every_system_is_found_by_its_key() {
    for system in System::all() {
        assert_eq!(System::named(system.key()), Some(system));
        assert_eq!(system.command(), format!("{}-app-support", system.key()));
    }
    assert_eq!(System::named("debian"), None);
}
