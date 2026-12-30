//! `losos-boxes route`, in the LosOS boxes machine: the other machines'
//! connections, passed on to the box each one names.

use std::collections::BTreeSet;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use losos_boxes::{
    hostname_addresses, http_host, tls_record_len, tls_server_name, Change, LososBox, NAMES_PORT,
    ROUTED_PORTS,
};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use serde_json::json;
use tracing::{debug, info, warn};

use super::discover::{run, PROBE_TIMEOUT};
use super::resolver::Varlink;

/// How long a connection `route` takes gets to say which box it is for.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// The most `route` reads of a request or `ClientHello` before it knows.
const HELLO_MAX: usize = 16 * 1024;
/// How long `route` waits before it browses or tells the host again, when
/// either stopped.
const ROUTE_RETRY: Duration = Duration::from_secs(5);

/// The LosOS boxes machine's half of the other machines' way to a box: it
/// browses for boxes, tells the host's relay their names whenever they
/// change, and passes on each connection to ports 80 and 443 that names one.
pub(super) fn route() -> Result<()> {
    let listeners = ROUTED_PORTS
        .into_iter()
        .map(|port| {
            // One socket for both families: the other machines are on
            // the machines' IPv4 network, but nothing here depends on it.
            TcpListener::bind(SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port))
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot listen on port {port}"))
                .map(|listener| (port, listener))
        })
        .collect::<Result<Vec<_>>>()?;
    let boxes = RwLock::new(BTreeSet::<String>::new());
    std::thread::scope(|scope| {
        for (port, listener) in &listeners {
            let boxes = &boxes;
            scope.spawn(move || {
                std::thread::scope(|connections| {
                    for stream in listener.incoming() {
                        match stream {
                            Ok(stream) => {
                                connections.spawn(move || {
                                    if let Err(e) = pass_on(stream, *port, boxes) {
                                        debug!(port, "{e:?}");
                                    }
                                });
                            }
                            Err(e) => warn!(port, error = %e, "cannot accept"),
                        }
                    }
                });
            });
        }
        loop {
            if let Err(e) = name_boxes_to_host(&boxes) {
                warn!("{e:?}");
            }
            boxes
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
            std::thread::sleep(ROUTE_RETRY);
        }
    })
}

/// Browses until resolved or the host stops, keeping `boxes` and the host's
/// list of names in step.
fn name_boxes_to_host(boxes: &RwLock<BTreeSet<String>>) -> Result<()> {
    let mut host =
        vsock::VsockStream::connect(&vsock::VsockAddr::new(vsock::VMADDR_CID_HOST, NAMES_PORT))
            .into_diagnostic()
            .wrap_err_with(|| {
                format!("cannot reach the host's relay on vsock port {NAMES_PORT}")
            })?;
    // An empty list first, so the host drops what an earlier run named.
    host.write_all(b"\n").into_diagnostic()?;
    info!("routing the other machines' connections to boxes");
    run(None, |change| {
        let mut present = boxes.write().unwrap_or_else(PoisonError::into_inner);
        match change {
            Change::Write(found) => {
                present.insert(found.host.clone());
            }
            Change::Remove(file) => {
                present.retain(|host| {
                    LososBox::new(host, 80, None).map(|b| b.file_name()) != Some(file.clone())
                });
            }
        }
        // A name on each line, and an empty line to end the list.
        let mut lines: Vec<&str> = present.iter().map(String::as_str).collect();
        lines.extend(["", ""]);
        host.write_all(lines.join("\n").as_bytes())
            .into_diagnostic()
            .wrap_err("the host's relay hung up")
    })?;
    Ok(())
}

/// Reads which box `client` is for, from its HTTP request or its TLS
/// `ClientHello`, and if that is a box present, connects it there.
fn pass_on(mut client: TcpStream, port: u16, boxes: &RwLock<BTreeSet<String>>) -> Result<()> {
    client
        .set_read_timeout(Some(HELLO_TIMEOUT))
        .into_diagnostic()?;
    let mut hello = Vec::new();
    let host = loop {
        let mut chunk = [0; 4096];
        let read = client.read(&mut chunk).into_diagnostic()?;
        if read == 0 {
            return Ok(());
        }
        hello.extend_from_slice(&chunk[..read]);
        let found = if port == 443 {
            tls_record_len(&hello)
                .filter(|len| hello.len() >= *len)
                .map(|len| tls_server_name(&hello[..len]))
        } else {
            http_host(&hello).map(Some)
        };
        match found {
            Some(Some(host)) => break host,
            Some(None) => {
                bail!("a TLS client on port {port} named no server");
            }
            None if hello.len() >= HELLO_MAX => {
                bail!("no host in {HELLO_MAX} bytes");
            }
            None => {}
        }
    };
    if !boxes
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&host)
    {
        bail!("{host} is not a LosOS box");
    }
    let mut resolver = Varlink::connect()?;
    let reply = resolver.call(
        "io.systemd.Resolve.ResolveHostname",
        &json!({ "name": host }),
    )?;
    let addresses = hostname_addresses(&reply);
    let mut server = addresses
        .iter()
        .find_map(|ip| TcpStream::connect_timeout(&SocketAddr::new(*ip, port), PROBE_TIMEOUT).ok())
        .ok_or_else(|| miette!("cannot reach {host} at {addresses:?}"))?;
    client.set_read_timeout(None).into_diagnostic()?;
    server.write_all(&hello).into_diagnostic()?;
    debug!(%host, port, "passing on");
    let (mut from_client, mut to_client) = (client.try_clone().into_diagnostic()?, client);
    let (mut from_server, mut to_server) = (server.try_clone().into_diagnostic()?, server);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let _ = io::copy(&mut from_client, &mut to_server);
            let _ = to_server.shutdown(Shutdown::Write);
        });
        let _ = io::copy(&mut from_server, &mut to_client);
        // The box is done; a client that keeps its end open is too.
        let _ = to_client.shutdown(Shutdown::Both);
    });
    Ok(())
}
