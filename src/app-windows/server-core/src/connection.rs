//! One connection, from its first message to its last.

use std::io::{BufReader, BufWriter, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use app_windows_protocol::secure::{Keys, Sealed};
use app_windows_protocol::{self as protocol, Message};
use crossbeam_channel::Receiver;

use crate::deadline::Within;
use crate::dispatch::Dispatch;
use crate::files::Incoming;
use crate::own_files::OwnFiles;
use crate::{Guest, Hub, Session};

/// What one connection keeps between its messages.
pub struct Connection<C> {
    pub guest: C,
    pub incoming: Incoming,
}

/// Serves one accepted connection until it ends.
pub fn serve<G: Guest>(guest: &Arc<G>, hub: &Arc<Hub>, stream: &TcpStream) {
    let peer = stream
        .peer_addr()
        .map_or_else(|_| String::new(), |a| a.to_string());
    let _ = stream.set_nodelay(true);
    let Ok(write_half) = stream.try_clone() else {
        return;
    };

    // Nobody gets as far as a session without the token, and from here on
    // everything both ways is sealed with keys made from it.
    let mut within = Within::new(stream, Duration::from_secs(10));
    let keys = match Keys::answer(&mut within, hub.token()) {
        Ok(keys) => keys,
        Err(e) => {
            eprintln!("{peer}: {e}");
            return;
        }
    };
    let sealed = keys.writer(write_half);
    let (session, rx) = Session::new(hub.next_id());
    let Ok(writer) = thread::Builder::new()
        .name("writer".into())
        .spawn(move || write_loop(sealed, &rx))
    else {
        return;
    };
    let mut reader = BufReader::new(keys.reader(within));
    let greeted = greet(guest.as_ref(), &mut reader)
        .and_then(|()| reader.get_mut().get_mut().lift().map_err(|e| e.to_string()));
    if let Err(message) = greeted {
        eprintln!("{peer}: {message}");
        session.error(message);
        drop(session);
        let _ = writer.join();
        return;
    }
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
            Ok(Message::Files) => {
                OwnFiles::serve(&session, &mut reader);
                break;
            }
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

/// Reads the host's hello and checks its version. It is a few bytes: the
/// big frames are for those who got past it.
fn greet<G: Guest>(guest: &G, reader: &mut impl Read) -> Result<(), String> {
    match protocol::read_up_to(reader, 4096) {
        Ok(Message::Hello(hello)) if hello.version == protocol::VERSION => Ok(()),
        Ok(Message::Hello(hello)) => Err(format!(
            "{} speaks version {}, not {}",
            guest.describe(),
            protocol::VERSION,
            hello.version
        )),
        Ok(_) => Err("expected hello".to_owned()),
        Err(e) => Err(format!("reading hello: {e}")),
    }
}

fn write_loop(stream: Sealed<TcpStream>, rx: &Receiver<Vec<u8>>) {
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
