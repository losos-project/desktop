//! Taking connections.

use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use crate::slots::Slots;
use crate::{clipboard, connection, Guest, Hub};

/// Takes connections on `listener` and watches the clipboard, on threads.
///
/// # Panics
///
/// When the system cannot start a thread.
pub fn serve<G: Guest>(guest: &Arc<G>, hub: &Arc<Hub>, listener: TcpListener) {
    let watcher = (guest.clone(), hub.clone());
    thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || clipboard::watch(&*watcher.0, &watcher.1))
        .expect("spawning the clipboard thread");
    let (guest, hub) = (guest.clone(), hub.clone());
    thread::Builder::new()
        .name("accept".into())
        .spawn(move || {
            let slots = Slots::new();
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        // Before any thread: whoever has no place is let go.
                        let Some(slot) = stream.peer_addr().ok().and_then(|a| slots.take(a.ip()))
                        else {
                            eprintln!("too many connections; one refused");
                            continue;
                        };
                        let (guest, hub) = (guest.clone(), hub.clone());
                        let started =
                            thread::Builder::new()
                                .name("connection".into())
                                .spawn(move || {
                                    connection::serve(&guest, &hub, &stream);
                                    drop(slot);
                                });
                        if let Err(e) = started {
                            eprintln!("starting a connection's thread: {e}");
                        }
                    }
                    Err(e) => eprintln!("accepting: {e}"),
                }
            }
        })
        .expect("spawning the accept thread");
}
