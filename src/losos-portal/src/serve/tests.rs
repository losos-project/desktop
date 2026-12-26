//! `serve` with a backend that is as slow to export its request objects as
//! GTK's is when D-Bus has to start it, and as strict about who asks as
//! derisk's.

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zvariant::Value;

use super::*;
use crate::tests::bus::Bus;
use crate::{
    backend, read_json, response, response_body, write_frame, write_json, Body, Reply, Request,
    CLOSE, FILE_CHOOSER, FRONTEND, REQUEST, SCREENSHOT,
};

/// A backend that opens a dialog nobody answers.
struct Slow {
    bus: Connection,
    /// How many times it is told to close before the object is there.
    early: u32,
    closes: AtomicU32,
}

impl Slow {
    fn serve(bus: Connection, interface: &str, early: u32) -> Arc<Slow> {
        let calls = MessageIterator::from(&bus);
        bus.request_name(backend(interface).unwrap()).unwrap();
        let slow = Arc::new(Slow {
            bus,
            early,
            closes: AtomicU32::new(0),
        });
        let serving = Arc::clone(&slow);
        thread::spawn(move || {
            let mut open = None;
            for call in calls {
                let call = call.unwrap();
                if call.message_type() == Type::MethodCall {
                    serving.handle(&call, &mut open);
                }
            }
        });
        slow
    }

    fn handle(&self, call: &zbus::Message, open: &mut Option<zbus::Message>) {
        let header = call.header();
        if header.interface().is_none_or(|i| i.as_str() != REQUEST) {
            *open = Some(call.clone());
            return;
        }
        if self.closes.fetch_add(1, Ordering::SeqCst) < self.early {
            let none = zbus::fdo::Error::UnknownObject("not exported yet".into());
            self.bus.reply_dbus_error(&header, none).unwrap();
            return;
        }
        self.bus.reply(&header, &()).unwrap();
        let ended = response_body(2, HashMap::new()).unwrap();
        let dialog = open.take().unwrap();
        self.bus
            .reply(&dialog.header(), &ended.structure().unwrap())
            .unwrap();
    }
}

/// A request to `interface`, sent the way the relay sends it.
fn ask(interface: &str, method: &str) -> (UnixStream, UnixStream) {
    let (mut relay, serve) = UnixStream::pair().unwrap();
    relay
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let body = Body::from_fields(vec![
        Value::from(zvariant::ObjectPath::try_from("/r/1").unwrap()),
        Value::from("org.example.App"),
        Value::from(""),
    ])
    .unwrap();
    let call = Request::Call {
        interface: interface.to_owned(),
        method: method.to_owned(),
        signature: body.signature,
        caller: None,
    };
    write_json(&mut relay, &call).unwrap();
    write_frame(&mut relay, &body.bytes).unwrap();
    (relay, serve)
}

#[test]
fn a_close_that_comes_before_the_request_object_still_closes_the_dialog() {
    let Some(bus) = Bus::start() else { return };
    let slow = Slow::serve(bus.connect(), FILE_CHOOSER, 3);
    let backends = Backends::on(bus.connect()).unwrap();
    let (mut relay, serve) = ask(FILE_CHOOSER, "OpenFile");
    // It was waiting when the portal machine came up.
    write_frame(&mut relay, CLOSE).unwrap();
    thread::spawn(move || backends.answer(serve));

    let reply: Reply = read_json(&mut relay).unwrap();
    assert!(reply.ok, "{reply:?}");
    let body = Body {
        signature: reply.signature.unwrap(),
        bytes: crate::expect_frame(&mut relay).unwrap(),
    };
    assert_eq!(response(&body).unwrap().0, 2);
    // Three times too early, once to close it, and never again.
    thread::sleep(Duration::from_millis(200));
    assert_eq!(slow.closes.load(Ordering::SeqCst), 4);
}

#[test]
fn a_backend_hears_from_the_frontends_name() {
    let Some(bus) = Bus::start() else { return };
    let strict = bus.connect();
    let calls = MessageIterator::from(&strict);
    strict.request_name(backend(SCREENSHOT).unwrap()).unwrap();
    let backends = Backends::on(bus.connect()).unwrap();
    let (_relay, serve) = ask(SCREENSHOT, "Screenshot");
    thread::spawn(move || backends.answer(serve));

    let call = calls
        .map(Result::unwrap)
        .find(|m| m.message_type() == Type::MethodCall)
        .unwrap();
    let owner = zbus::blocking::fdo::DBusProxy::new(&strict)
        .unwrap()
        .get_name_owner(FRONTEND.try_into().unwrap())
        .unwrap();
    assert_eq!(call.header().sender(), Some(&*owner));
}
