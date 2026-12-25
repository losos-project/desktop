//! The host: listens for the machines, and starts a thread for each
//! connection, key and forwarded port.

mod connections;
mod hidraw;
mod machines;
mod route;

use std::net::{Ipv4Addr, TcpListener};
use std::sync::Mutex;

use crossbeam_channel::bounded;
use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::{info, warn};
use vsock::{VsockAddr, VsockListener, VMADDR_CID_ANY};

use losos_tokens::{Lease, Services, KEYS_PORT, SMART_CARDS_PORT};

use crate::options::HostOptions;
use connections::{forward, serve_cards, serve_keys};
use hidraw::watch_keys;
use machines::Machine;
use route::{route, Event};

/// Reports the router keeps for one machine before it drops them: a slow
/// machine loses its own conversation and nobody else's.
const QUEUE: usize = 256;

pub(super) fn host(options: HostOptions) -> Result<()> {
    let listen = |port: u32| {
        VsockListener::bind(&VsockAddr::new(VMADDR_CID_ANY, port))
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot listen on vsock port {port}"))
    };
    let (keys, cards) = (listen(KEYS_PORT)?, listen(SMART_CARDS_PORT)?);
    info!(
        keys = KEYS_PORT,
        smart_cards = SMART_CARDS_PORT,
        "relaying security keys and smart card readers to the machines"
    );
    let forwards = options
        .forward
        .iter()
        .map(|&port| {
            TcpListener::bind((Ipv4Addr::LOCALHOST, port))
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot listen on localhost port {port}"))
                .map(|listener| (port, listener))
        })
        .collect::<Result<Vec<_>>>()?;
    let (events, heard) = bounded::<Event>(QUEUE);
    let lease = Mutex::new(Lease::default());
    let services = Mutex::new(Services::<Machine>::default());
    let (options, services) = (&options, &services);
    std::thread::scope(|scope| {
        scope.spawn(move || route(heard));
        for (port, listener) in forwards {
            info!(
                port,
                "passing localhost connections to the machine that serves them"
            );
            scope.spawn(move || forward(scope, port, listener, services));
        }
        scope.spawn({
            let events = events.clone();
            move || watch_keys(scope, events)
        });
        scope.spawn(|| {
            let mut next = 0u64;
            for stream in keys.incoming() {
                let stream = match stream {
                    Ok(s) => s,
                    Err(e) => {
                        warn!(error = %e, "cannot accept");
                        continue;
                    }
                };
                next += 1;
                let (id, events) = (next, events.clone());
                scope.spawn(move || {
                    if let Err(e) = serve_keys(id, stream, events, options, services) {
                        warn!("{e:?}");
                    }
                });
            }
        });
        for stream in cards.incoming() {
            match stream {
                Ok(stream) => {
                    let lease = &lease;
                    scope.spawn(move || {
                        if let Err(e) = serve_cards(stream, lease, options) {
                            warn!("{e:?}");
                        }
                    });
                }
                Err(e) => warn!(error = %e, "cannot accept"),
            }
        }
    });
    Ok(())
}
