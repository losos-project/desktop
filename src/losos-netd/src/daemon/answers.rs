//! The answers to nmcli: each request to the function that does it, under the
//! daemon's lock.

mod devices;
mod saved;
mod wifi;

use losos_netd::nmcli::{self, Output, Request, Row};

use super::Shared;

type Answer = Result<String, (i32, String)>;

fn fail(code: i32, text: impl Into<String>) -> (i32, String) {
    (code, text.into())
}

/// The rows as the caller asked for them to be printed.
fn text(out: &Output, rows: &[Row], default: &[&str]) -> Answer {
    nmcli::format(rows, out, default).map_err(|e| fail(2, e))
}

pub(super) fn handle(shared: &Shared, command: &nmcli::Command, secret: &str) -> Answer {
    let out = &command.output;
    let mut state = shared.state.lock().unwrap();
    match &command.request {
        Request::General => devices::general(&state, out),
        Request::Devices => devices::list(&state, out),
        Request::WifiRescan { ifname } => wifi::rescan(shared, state, ifname.as_deref()),
        Request::WifiList { ifname, rescan } => wifi::list(&state, out, ifname.as_deref(), *rescan),
        Request::Connections => saved::list(&state, out),
        Request::Connection { key } => saved::show(&state, out, key),
        Request::Add(add) => saved::add(&mut state, add),
        Request::Delete { key } => saved::delete(&mut state, key),
        Request::Down { key } => saved::down(&mut state, key),
        Request::DeviceConnect { device, connect } => {
            devices::connect(&mut state, device, *connect)
        }
        Request::Radio { on } => Ok(devices::radio(&mut state, *on)),
        Request::Up { key, passwd_file } => {
            let secret = passwd_file.is_some().then_some(secret);
            wifi::up(shared, state, key, secret, command.wait)
        }
        Request::Monitor => unreachable!("answered before"),
    }
}
