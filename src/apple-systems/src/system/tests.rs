use super::*;

#[test]
fn a_system_is_found_by_the_name_of_its_program() {
    for system in System::all() {
        assert_eq!(System::named(system.key()), Some(system));
        assert_eq!(system.command(), format!("{}-app-support", system.key()));
    }
    assert_eq!(System::named("visionos"), None);
}
