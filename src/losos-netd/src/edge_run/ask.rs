//! How the edges are asked: the HTTP client, the names it needs and what a
//! refusal means.

use std::net::{IpAddr, ToSocketAddrs};
use std::time::Duration;

use losos_netd::edge::{Status, TOR_SOCKS_PORT};

use super::{blocked, View};

/// How long a look waits on any one edge.
const ASK: Duration = Duration::from_secs(10);

/// What the edge said when it refused.
pub(super) fn refusal(exit: &str, e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403) => {
            format!("{exit} does not let this account out (ask its operator to mark it `exit`)")
        }
        ureq::Error::StatusCode(401) => format!("{exit} does not know this id and token"),
        ureq::Error::StatusCode(503) => format!("{exit} has no room on its exit, or none"),
        e => format!("cannot enrol at {exit}: {e}"),
    }
}

/// The client for the edges: straight out, or in schizo mode through Tor's
/// SOCKS on the gateway, which resolves the names too.
pub(super) fn agent(view: &View) -> Result<ureq::Agent, Box<Status>> {
    let mut config = ureq::Agent::config_builder()
        .timeout_global(Some(ASK))
        .user_agent("losos-netd");
    if view.schizo {
        let Some(gateway) = &view.gateway else {
            return Err(Box::new(blocked("schizo mode has no gateway".to_owned())));
        };
        let proxy = ureq::Proxy::new(&format!("socks5h://{gateway}:{TOR_SOCKS_PORT}"))
            .map_err(|e| Box::new(blocked(format!("Tor's SOCKS: {e}"))))?;
        config = config.proxy(Some(proxy));
    }
    Ok(config.build().into())
}

/// Every address `host` resolves to, through this machine's resolver.
pub(super) fn resolve(host: &str) -> Vec<IpAddr> {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = host.parse() {
        return vec![ip];
    }
    (host, 0)
        .to_socket_addrs()
        .map(|it| it.map(|a| a.ip()).collect())
        .unwrap_or_default()
}
