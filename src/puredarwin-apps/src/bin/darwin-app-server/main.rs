//! `PureDarwin`'s app server, which runs inside it (docs/macos-apps.md#puredarwin).
//!
//! It tells the PC which apps there are, and starts the one it is asked for
//! under waypipe, which sends the app's windows to the PC instead of
//! `PureDarwin`'s own desktop. Only the PC can reach it.

mod apps;
mod bundle;
mod icon;
mod session;

use std::{process::ExitCode, thread};

use puredarwin_apps::Port;
use vsock::{VMADDR_CID_ANY, VsockListener};

use crate::session::Session;

fn main() -> ExitCode {
    let port = Port::Apps as u32;
    let listener = match VsockListener::bind_with_cid_port(VMADDR_CID_ANY, port) {
        Ok(listener) => listener,
        Err(why) => {
            eprintln!("darwin-app-server: listening on vsock port {port}: {why}");
            return ExitCode::FAILURE;
        }
    };
    loop {
        match listener.accept() {
            Ok((stream, peer)) => {
                thread::spawn(move || Session::new(stream, peer).serve());
            }
            Err(why) => eprintln!("darwin-app-server: {why}"),
        }
    }
}
