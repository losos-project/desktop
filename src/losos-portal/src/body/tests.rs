//! A request's body through a real session bus and back, as `forward`
//! receives it and `serve` sends it on: every value the portals use keeps
//! its type.

use std::collections::HashMap;
use std::thread;

use zbus::blocking::MessageIterator;
use zvariant::Value;

use super::*;
use crate::tests::bus::Bus;

#[test]
fn bodies_cross_a_bus_unchanged() {
    let Some(bus) = Bus::start() else { return };
    let server = bus.connect();
    let calls = MessageIterator::from(&server);
    server.request_name("org.example.Echo").unwrap();
    let echo = thread::spawn(move || {
        for message in calls {
            let message = message.unwrap();
            if message.message_type() != zbus::message::Type::MethodCall {
                continue;
            }
            // What forward does with a request, then what serve does.
            let body = Body::of(&message).unwrap();
            let sent = Body {
                signature: body.signature.clone(),
                bytes: body.bytes.clone(),
            };
            server
                .reply(&message.header(), &sent.structure().unwrap())
                .unwrap();
            return body.signature;
        }
        String::new()
    });

    let client = bus.connect();
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("multiple", Value::from(true));
    options.insert("current_name", Value::from("notes.txt"));
    options.insert(
        "filters",
        Value::from(vec![("Text", vec![(0u32, "*.txt")])]),
    );
    let handle =
        zvariant::ObjectPath::try_from("/org/freedesktop/portal/desktop/request/1_2/t").unwrap();
    let reply = client
        .call_method(
            Some("org.example.Echo"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.impl.portal.FileChooser"),
            "OpenFile",
            &(
                handle.clone(),
                "org.example.App",
                "",
                "Open a file",
                options,
            ),
        )
        .unwrap();
    let (got_handle, app, parent, title, got): (
        zvariant::OwnedObjectPath,
        String,
        String,
        String,
        HashMap<String, zvariant::OwnedValue>,
    ) = reply.body().deserialize().unwrap();
    assert_eq!(got_handle.as_str(), handle.as_str());
    assert_eq!(
        (app.as_str(), parent.as_str(), title.as_str()),
        ("org.example.App", "", "Open a file")
    );
    assert!(bool::try_from(&got["multiple"]).unwrap());
    assert!(got.contains_key("filters"));
    assert_eq!(echo.join().unwrap(), "osssa{sv}");
}
