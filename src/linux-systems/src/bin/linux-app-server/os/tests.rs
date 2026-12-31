use super::Os;

#[test]
fn systems_are_called_what_people_call_them() {
    let name = |text| Os::named(text);
    let ubuntu = "PRETTY_NAME=\"Ubuntu 26.04 LTS\"\nNAME=\"Ubuntu\"\n";
    assert_eq!(name(ubuntu).as_deref(), Some("Ubuntu"));
    assert_eq!(name("NAME=\"Fedora Linux\"\n").as_deref(), Some("Fedora"));
    assert_eq!(name(""), None);
}

#[test]
fn a_failure_is_the_last_error() {
    let said = "W: something\nE: Unable to correct problems, you have held broken packages.\n\n";
    assert_eq!(
        Os::reason(said),
        "Unable to correct problems, you have held broken packages."
    );
    assert_eq!(Os::reason("first\nlast\n"), "last");
    assert_eq!(Os::reason(""), "its installer failed");
}
