//! A session between an app and a bus that are both the test's.

use std::collections::HashMap;
use std::io::{IoSlice, pipe};
use std::mem::MaybeUninit;
use std::os::fd::AsFd;

use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
use zbus::zvariant::{ObjectPath, Value};

use super::*;

fn call(interface: &str, member: &str) -> Vec<u8> {
    let options = HashMap::from([("handle_token", Value::from("tok"))]);
    let call = zbus::Message::method_call("/org/freedesktop/portal/desktop", member).unwrap();
    let call = call.interface(interface).unwrap();
    call.build(&(0_u32, options)).unwrap().data().to_vec()
}

fn read(mut app: &UnixStream) -> Message {
    let mut first = [0];
    app.read_exact(&mut first).unwrap();
    Message::read(first[0], &mut app).unwrap()
}

/// Sends `call` with an open file, where the host's answer is `host`. The
/// result is `count` messages the app then gets, and what the file got.
fn after(call: &[u8], host: &'static [u8], count: usize) -> (Vec<Message>, Vec<u8>) {
    let _bus = crate::portal::TESTS.lock().unwrap();
    let (app, end) = UnixStream::pair().unwrap();
    let (mut bus, proxy) = UnixStream::pair().unwrap();
    let (mut file, theirs) = pipe().unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            let done = || proxy.shutdown(Shutdown::Both).unwrap();
            Session::with(&end, || Ok(host)).run(&proxy, &proxy, done);
        });
        (&app).write_all(b"BEGIN\r\n").unwrap();
        // The first message to the app has the name the bus gave it.
        let hello = zbus::Message::signal("/a", "b.c", "D").unwrap();
        let hello = hello.destination(":1.7").unwrap().build(&()).unwrap();
        bus.write_all(hello.data()).unwrap();
        assert_eq!(read(&app).bytes(), &**hello.data());

        let files = [theirs.as_fd()];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        assert!(control.push(SendAncillaryMessage::ScmRights(&files)));
        let call = [IoSlice::new(call)];
        sendmsg(&app, &call, &mut control, SendFlags::empty()).unwrap();
        drop(theirs);
        let messages = (0..count).map(|_| read(&app)).collect();
        let mut secret = Vec::new();
        file.read_to_end(&mut secret).unwrap();

        // What has no file goes on to the bus, and what had one did not.
        (&app).write_all(hello.data()).unwrap();
        app.shutdown(Shutdown::Write).unwrap();
        let mut passed = Vec::new();
        bus.read_to_end(&mut passed).unwrap();
        assert_eq!(passed, [b"BEGIN\r\n", &**hello.data()].concat());
        (messages, secret)
    })
}

fn error(message: &Message) -> String {
    message.header().unwrap().error_name().unwrap().to_string()
}

#[test]
fn an_app_gets_its_secret_as_from_the_portal() {
    let call = call("org.freedesktop.portal.Secret", "RetrieveSecret");
    for (host, reply, secret) in [
        (b":1.3\n0 6\nsecret".as_slice(), 0, b"secret".as_slice()),
        (b":1.3\n1 0\n", 1, b""),
        // The host's side broke: nothing, rather than a part.
        (b":1.3\n0 6\nsec", 2, b""),
    ] {
        let (messages, got) = after(&call, host, 2);
        assert_eq!(got, secret);
        let path = "/org/freedesktop/portal/desktop/request/1_7/tok";
        let body = messages[0].body();
        let (request, _) = body.deserialize::<ObjectPath>().unwrap();
        assert_eq!(request, path);
        let (end, body) = (messages[1].header().unwrap(), messages[1].body());
        assert_eq!(end.sender().unwrap(), ":1.3");
        assert_eq!(end.path().unwrap(), path);
        let (body, _) = body.deserialize::<(u32, HashMap<&str, Value>)>().unwrap();
        assert_eq!(body.0, reply);
    }
}

#[test]
fn what_cannot_be_done_is_an_error() {
    let secret = call("org.freedesktop.portal.Secret", "RetrieveSecret");
    let (messages, got) = after(&secret, b"", 1);
    assert_eq!(error(&messages[0]), "org.freedesktop.portal.Error.Failed");
    assert_eq!(got, b"");
    let print = call("org.freedesktop.portal.Print", "Print");
    let (messages, _) = after(&print, b":1.3\n0 1\nx", 1);
    assert_eq!(
        error(&messages[0]),
        "org.freedesktop.DBus.Error.NotSupported"
    );
}
