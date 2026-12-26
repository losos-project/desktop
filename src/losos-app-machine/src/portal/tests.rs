//! The portal's name on the session bus, and a call that reaches it.

use std::os::fd::AsFd;

use super::*;
use crate::message::Message;
use zbus::zvariant::Fd;

fn call(
    destination: &str,
    interface: &str,
    member: &str,
    body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Vec<u8> {
    zbus::Message::method_call("/org/freedesktop/portal/Flatpak", member)
        .unwrap()
        .destination(destination)
        .unwrap()
        .interface(interface)
        .unwrap()
        .build(body)
        .unwrap()
        .data()
        .to_vec()
}

#[test]
fn a_property_get_is_sent_as_it_was() {
    let get = call(
        NAME,
        "org.freedesktop.DBus.Properties",
        "Get",
        &("org.freedesktop.portal.Flatpak", "version"),
    );
    let message = Message::read(get[0], &mut &get[1..]).unwrap();
    let rebuilt = as_call(
        &message.header().unwrap(),
        &message,
        std::num::NonZeroU32::MIN,
    )
    .unwrap();
    let body = rebuilt.body();
    let (iface, prop) = body.deserialize::<(&str, &str)>().unwrap();
    assert_eq!((iface, prop), (NAME, "version"));
}

#[test]
fn an_open_file_goes_with_the_call() {
    let (_file, theirs) = std::io::pipe().unwrap();
    let take = zbus::Message::method_call("/org/freedesktop/portal/Flatpak", "Take")
        .unwrap()
        .destination(NAME)
        .unwrap()
        .interface(NAME)
        .unwrap()
        .build(&(Fd::from(theirs.as_fd()),))
        .unwrap();
    let data = take.data();
    let files: Vec<_> = data
        .fds()
        .iter()
        .map(|fd| fd.as_fd().try_clone_to_owned().unwrap())
        .collect();
    let bytes = data.to_vec();
    let message = Message::read(bytes[0], &mut &bytes[1..])
        .unwrap()
        .with_files(files);
    let rebuilt = as_call(
        &message.header().unwrap(),
        &message,
        std::num::NonZeroU32::MIN,
    )
    .unwrap();
    assert_ne!(rebuilt.data().fds().len(), 0);
}

#[test]
fn a_call_for_the_portal_is_the_portal() {
    let get = call(
        NAME,
        "org.freedesktop.DBus.Properties",
        "Get",
        &("org.freedesktop.portal.Flatpak", "version"),
    );
    let get = Message::read(get[0], &mut &get[1..]).unwrap();
    assert!(is(&get.header().unwrap()));
    let ask = call(
        "org.freedesktop.DBus",
        "org.freedesktop.DBus",
        "GetNameOwner",
        &NAME,
    );
    let message = Message::read(ask[0], &mut &ask[1..]).unwrap();
    let header = message.header().unwrap();
    assert!(asks(&header, &message));
    assert!(!is(&header));
}
