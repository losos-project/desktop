//! The portal on a real session, as an app talks to it.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::thread;

use super::*;
use crate::session::Session;
use zbus::zvariant::Value;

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

fn read(mut app: &UnixStream) -> Message {
    let mut first = [0];
    app.read_exact(&mut first).unwrap();
    Message::read(first[0], &mut app).unwrap()
}

#[test]
fn the_portal_bus_accepts_us() {
    let (ours, theirs) = UnixStream::pair().unwrap();
    thread::spawn(move || serve(theirs));
    Client::of(ours).unwrap();
}

#[test]
fn the_portal_bus_is_where_the_app_can_see() {
    let _tests = TESTS.lock().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let portal = folder.path().join("portal-bus");
    let listener = std::os::unix::net::UnixListener::bind(&portal).unwrap();
    thread::spawn(move || {
        let (peer, _) = listener.accept().unwrap();
        serve(peer);
    });
    super::with_bus(portal, || Client::connect().unwrap());
}

#[test]
fn the_app_sees_the_portal_on_the_session_bus() {
    let _tests = TESTS.lock().unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    thread::spawn(move || serve(theirs));
    let client = Client::of(ours).unwrap();
    let (app, end) = UnixStream::pair().unwrap();
    app.set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    let (mut host, proxy) = UnixStream::pair().unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            let done = || proxy.shutdown(std::net::Shutdown::Both).unwrap();
            let session = Session::with(&end, || Ok(&b""[..]));
            let _ = session.portal.set(client);
            session.run(&proxy, &proxy, done);
        });
        (&app).write_all(b"BEGIN\r\n").unwrap();
        let hello = zbus::Message::signal("/a", "b.c", "D")
            .unwrap()
            .destination(":1.7")
            .unwrap()
            .build(&())
            .unwrap();
        host.write_all(hello.data()).unwrap();
        assert_eq!(read(&app).bytes(), &**hello.data());

        let ask = call(
            "org.freedesktop.DBus",
            "org.freedesktop.DBus",
            "GetNameOwner",
            &NAME,
        );
        (&app).write_all(&ask).unwrap();
        let owner = read(&app);
        let (name, _) = owner.body().deserialize::<String>().unwrap();
        assert_eq!(name, OWNER);

        let get = call(
            NAME,
            "org.freedesktop.DBus.Properties",
            "Get",
            &("org.freedesktop.portal.Flatpak", "version"),
        );
        (&app).write_all(&get).unwrap();
        let reply = read(&app);
        let body = reply.body();
        let (version, _) = body.deserialize::<Value>().unwrap();
        assert_eq!(u32::try_from(version).unwrap(), 7);

        app.shutdown(std::net::Shutdown::Write).unwrap();
        let mut passed = Vec::new();
        host.read_to_end(&mut passed).unwrap();
        assert_eq!(passed, b"BEGIN\r\n");
    });
}

fn serve(mut peer: UnixStream) {
    let mut first = [0];
    peer.read_exact(&mut first).unwrap();
    let _ = crate::auth::Auth::line(first[0], &mut peer).unwrap();
    peer.write_all(b"OK 1\r\n").unwrap();
    peer.read_exact(&mut first).unwrap();
    let _ = crate::auth::Auth::line(first[0], &mut peer).unwrap();
    peer.write_all(b"AGREE_UNIX_FD\r\n").unwrap();
    peer.read_exact(&mut first).unwrap();
    let _ = crate::auth::Auth::line(first[0], &mut peer).unwrap();
    loop {
        let mut files = crate::files::Files::from(&peer);
        if files.read_exact(&mut first).is_err() {
            return;
        }
        let Ok(message) = Message::read(first[0], &mut files) else {
            return;
        };
        let Ok(header) = message.header() else {
            continue;
        };
        if header.message_type() != Type::MethodCall {
            continue;
        }
        let member = header
            .member()
            .map(|name| name.as_str().to_owned())
            .unwrap_or_default();
        let reply = zbus::Message::method_return(&header).unwrap();
        let reply = match member.as_str() {
            "Hello" => reply.build(&":1.1").unwrap(),
            "Get" => reply.build(&Value::from(7_u32)).unwrap(),
            _ => reply.build(&()).unwrap(),
        };
        let data = reply.data();
        crate::files::Files::send(&peer, data, data.fds()).unwrap();
    }
}
