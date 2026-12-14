//! Taking connections.

use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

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
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let (guest, hub) = (guest.clone(), hub.clone());
                        thread::spawn(move || connection::serve(&guest, &hub, &stream));
                    }
                    Err(e) => eprintln!("accepting: {e}"),
                }
            }
        })
        .expect("spawning the accept thread");
}
