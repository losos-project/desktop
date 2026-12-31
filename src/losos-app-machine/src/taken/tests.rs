use std::os::unix::net::UnixStream;

use super::*;
use crate::owned::Owned;

/// Whether a call for `name` stays in a machine that keeps these names.
fn stays(names: &str, member: &str, name: &str) -> bool {
    let call = zbus::Message::method_call("/org/freedesktop/DBus", member).unwrap();
    let call = call.destination("org.freedesktop.DBus").unwrap();
    let call = call.interface("org.freedesktop.DBus").unwrap();
    let call = if member == "RequestName" {
        call.build(&(name, 4_u32)).unwrap()
    } else {
        call.build(&name).unwrap()
    };
    let bytes = call.data().to_vec();
    let message = Message::read(bytes[0], &mut &bytes[1..]).unwrap();
    let (app, _) = UnixStream::pair().unwrap();
    let session = Session::with(&app, || Ok::<_, std::io::Error>(std::io::empty()));
    let session = session.keeping(Owned::listed(names));
    session.stays(&message.header().unwrap(), &message)
}

#[test]
fn only_the_apps_own_names_stay() {
    let names = "org.gimp.GIMP.* proton.vpn.app.gtk";
    assert!(stays(names, "RequestName", "org.gimp.GIMP"));
    assert!(stays(names, "ReleaseName", "org.gimp.GIMP.Two"));
    assert!(stays(names, "RequestName", "proton.vpn.app.gtk"));
    assert!(!stays(names, "RequestName", "proton.vpn.app.gtk.two"));
    assert!(!stays(names, "RequestName", "org.gimp.GIMPS"));
    assert!(!stays(names, "GetNameOwner", "org.gimp.GIMP"));
    assert!(!stays("", "RequestName", "org.gimp.GIMP"));
}
