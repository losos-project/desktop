//! One connection, from its first message to its last.

use std::io::{BufReader, BufWriter, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use app_windows_protocol::{self as protocol, Message};
use crossbeam_channel::Receiver;

use crate::dispatch::Dispatch;
use crate::files::Incoming;
use crate::{Guest, Hub, Session};

/// What one connection keeps between its messages.
pub struct Connection<C> {
    pub guest: C,
    pub incoming: Incoming,
}

/// Serves one accepted connection until it ends.
pub fn serve<G: Guest>(guest: &Arc<G>, hub: &Arc<Hub>, stream: TcpStream) {
    let peer = stream
        .peer_addr()
        .map(|a| a.to_string())
        .unwrap_or_default();
    let _ = stream.set_nodelay(true);
    let Ok(write_half) = stream.try_clone() else {
        return;
    };
    let (session, rx) = Session::new(hub.next_id());
    let writer = thread::spawn(move || write_loop(write_half, &rx));

    // Nobody gets as far as a session without the token.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(&stream);
    if let Err(message) = greet(guest.as_ref(), hub, &mut reader) {
        eprintln!("{peer}: {message}");
        session.error(message);
        drop(session);
        let _ = writer.join();
        return;
    }
    let _ = stream.set_read_timeout(None);
    session.reply(&Message::Welcome(guest.welcome()));
    hub.add(session.clone());
    eprintln!("{peer}: connected as {}", session.id());

    let mut state = Connection {
        guest: guest.connect(),
        incoming: Incoming::new(guest.downloads(), G::open_file),
    };
    let dispatch = Dispatch::new(guest, hub, &session);
    loop {
        match protocol::read(&mut reader) {
            Ok(message) => dispatch.handle(&mut state, message),
            Err(e) => {
                eprintln!("{peer}: {e}");
                break;
            }
        }
    }
    guest.disconnect(&mut state.guest);
    hub.remove(session.id());
    drop(session);
    let _ = writer.join();
}

/// Reads the host's hello and checks its version and token.
fn greet<G: Guest>(guest: &G, hub: &Hub, reader: &mut BufReader<&TcpStream>) -> Result<(), String> {
    match protocol::read(reader) {
        Ok(Message::Hello(hello)) if hello.version != protocol::VERSION => Err(format!(
            "{} speaks version {}, not {}",
            guest.describe(),
            protocol::VERSION,
            hello.version
        )),
        Ok(Message::Hello(hello)) if protocol::token_matches(&hello.token, hub.token()) => Ok(()),
        Ok(Message::Hello(_)) => Err("wrong token".to_owned()),
        Ok(_) => Err("expected hello".to_owned()),
        Err(e) => Err(format!("reading hello: {e}")),
    }
}

fn write_loop(stream: TcpStream, rx: &Receiver<Vec<u8>>) {
    let mut out = BufWriter::with_capacity(1 << 20, stream);
    while let Ok(bytes) = rx.recv() {
        if out.write_all(&bytes).is_err() {
            return;
        }
        // Flushing only once the queue is empty lets a burst of pictures
        // go out in few writes.
        if rx.is_empty() && out.flush().is_err() {
            return;
        }
    }
    let _ = out.flush();
}
