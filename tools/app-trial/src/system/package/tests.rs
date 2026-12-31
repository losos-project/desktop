use super::*;

#[test]
fn it_is_read_as_it_is_written() {
    let text = "gimp|org.gimp.GIMP|https://example.org/pool/gimp_3.0.8-1_amd64.deb";
    let package = Package::read(text).unwrap();
    assert_eq!(package.words(), text);
    assert_eq!(package.entry(), Some("org.gimp.GIMP"));
    assert_eq!(package.file(System::Ubuntu), "gimp.deb");
    let app = package.app(System::Ubuntu);
    assert_eq!((app.id(), app.version()), ("ubuntu.gimp", "3.0.8-1"));
    assert!(app.is_named());
}

#[test]
fn a_makers_own_package_may_have_no_version() {
    let url = "https://example.org/get?platform=linux&format=rpm";
    let package = Package::new("chat", "-", url).unwrap();
    assert_eq!(package.entry(), None);
    assert_eq!(package.app(System::Fedora).version(), "");
    let named = "https://example.org/mousepad-0.6.5-1.fc45.x86_64.rpm";
    let package = Package::new("mousepad", "org.xfce.mousepad.desktop", named).unwrap();
    assert_eq!(package.entry(), Some("org.xfce.mousepad"));
    assert_eq!(package.app(System::Fedora).version(), "0.6.5-1.fc45");
}

#[test]
fn what_could_be_a_command_is_no_package() {
    for text in [
        "gimp",
        "gimp|x|http://example.org/a.deb",
        "../gimp|x|https://example.org/a b.deb",
        "gimp|$(id)|https://example.org/a.deb",
        "|x|https://example.org/a.deb",
    ] {
        assert!(Package::read(text).is_err(), "{text}");
    }
}
