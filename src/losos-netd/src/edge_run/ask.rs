//! How the edges are asked: the HTTP client and its questions, the names it
//! needs and what a refusal means.

use std::net::{IpAddr, ToSocketAddrs};
use std::time::Duration;

use losos_edge_path::{parse_described, Described};
use losos_netd::edge::{Account, Enrolled, Status, TOR_SOCKS_PORT};

use super::{blocked, View};

/// How long a look waits on any one edge.
const ASK: Duration = Duration::from_secs(10);

/// The client for the edges.
pub(super) struct Asker {
    agent: ureq::Agent,
}

impl Asker {
    /// Straight out, or in schizo mode through Tor's SOCKS on the gateway,
    /// which resolves the names too.
    pub(super) fn new(view: &View) -> Result<Self, Box<Status>> {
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
        Ok(Self {
            agent: config.build().into(),
        })
    }

    fn get(&self, url: &str) -> Option<String> {
        let mut answer = self.agent.get(url).call().ok()?;
        answer.body_mut().read_to_string().ok()
    }

    /// Whether the edge at `url` answers at all.
    pub(super) fn answered(&self, url: &str) -> bool {
        self.get(&format!("{url}/health")).is_some()
    }

    /// What the edge at `url` says it is.
    pub(super) fn describe(&self, url: &str) -> Option<Described> {
        parse_described(&self.get(&format!("{url}/cluster/secondary"))?)
    }

    /// Enrols this machine's WireGuard `key` at `exit`.
    pub(super) fn enrol(
        &self,
        exit: &str,
        account: &Account,
        key: &str,
    ) -> Result<Enrolled, String> {
        self.agent
            .post(&format!("{exit}/exit"))
            .send_json(serde_json::json!({
                "appliance_id": account.id,
                "token": account.token,
                "public_key": key,
            }))
            .map_err(|e| refusal(exit, e))?
            .body_mut()
            .read_json()
            .map_err(|e| format!("{exit} answered something else: {e}"))
    }
}

/// What the edge said when it refused.
fn refusal(exit: &str, e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403) => {
            format!("{exit} does not let this account out (ask its operator to mark it `exit`)")
        }
        ureq::Error::StatusCode(401) => format!("{exit} does not know this id and token"),
        ureq::Error::StatusCode(503) => format!("{exit} has no room on its exit, or none"),
        e => format!("cannot enrol at {exit}: {e}"),
    }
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
