//! One look for an edge: the rule's choice, its exit, the enrolment and the
//! tunnel.

use std::time::{SystemTime, UNIX_EPOCH};

use losos_edge_path::{
    assemble_with, bracketed_host, choose_path, host_of, EdgePath, PathRule, Source,
};
use losos_netd::edge::{exit_addresses_ok, exit_url, Account, Enrolled, Status};
use tracing::info;

use super::ask::{resolve, Asker};
use super::browse::browse;
use super::tunnel::{public_key, tunnel_up};
use super::{Current, View};

/// One look: the rule's edge, its exit, the enrolment and the tunnel.
pub(super) fn look(
    view: &View,
    account: &Account,
    current: &mut Current,
) -> Result<Status, Box<Status>> {
    let mut look = Look {
        view,
        account,
        asker: Asker::new(view)?,
        status: Status::default(),
    };
    let path = look.choose(current)?;
    let exit = look.exit(&path)?;
    let enrolled = look.enrol(&exit, current)?;
    if view.schizo {
        look.through_tor(&exit, &enrolled)?;
    } else {
        look.through_tunnel(&exit, &enrolled, current)?;
    }
    look.status.state = "up";
    Ok(look.status)
}

/// What a look goes by, and the status as far as it has come.
struct Look<'a> {
    view: &'a View,
    account: &'a Account,
    asker: Asker,
    status: Status,
}

impl Look<'_> {
    /// The status when the look ends here, for `reason`.
    fn fail(&self, reason: String) -> Box<Status> {
        Box::new(Status {
            state: "blocked",
            reason: Some(reason),
            ..self.status.clone()
        })
    }

    /// The edge the rule takes, out of those on the network and the one set.
    fn choose(&mut self, current: &mut Current) -> Result<EdgePath, Box<Status>> {
        // No LAN in schizo mode: nothing of the PC's reaches it.
        let adverts = (!self.view.schizo).then(|| browse(&self.view.cards));
        let configured = self.account.url.as_deref();
        // The rule takes only an edge it could tunnel to; the configured one's
        // endpoint is not this machine's business, so any will do.
        let configured_tunnel = configured.map(|u| format!("{}:443", bracketed_host(u)));
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let found = assemble_with(
            adverts.as_deref(),
            configured,
            configured_tunnel.as_deref(),
            |url: &str| self.asker.answered(url),
            |url: &str| self.asker.describe(url),
            |_| None,
            now,
        );
        let rule = PathRule {
            current: current.path.as_deref(),
            seed: &self.account.id,
            ..PathRule::default()
        };
        let Some(path) = choose_path(&found.edges, &rule).path else {
            let mut status = self.fail(match configured {
                Some(u) => format!("no edge answered, not even {u}"),
                None => "no edge answered on this network, and none is set".to_owned(),
            });
            if !current.up {
                status.state = "searching";
            }
            return Err(status);
        };
        current.path = Some(path.url.clone());
        self.status.edge = Some(path.url.clone());
        self.status.source = Some(match path.source {
            Source::Lan => "lan",
            Source::Configured => "configured",
        });
        self.status.tier = Some(path.tier.as_str());
        Ok(path)
    }

    /// The exit's URL for the chosen edge, once it may carry the traffic.
    fn exit(&mut self, path: &EdgePath) -> Result<String, Box<Status>> {
        let listed = self.asker.describe(&path.url).map(|d| d.officials);
        let officials: Vec<String> = listed
            .into_iter()
            .flatten()
            .map(|o| o.url)
            .filter(|u| self.asker.answered(u))
            .collect();
        let Some(exit) = exit_url(path, &officials, &self.account.id) else {
            return Err(self.fail(format!(
                "{} is a gateway that lists no edge on the internet",
                path.url
            )));
        };
        self.status.exit = Some(exit.clone());
        // Through Tor every name resolves to Tor's own stand-in, so what the
        // exit is is the rule's word: an edge on the internet, never a gateway.
        if !self.view.schizo {
            exit_addresses_ok("the exit", &resolve(&host_of(&exit)), &self.view.nets)
                .map_err(|e| self.fail(e))?;
        }
        Ok(exit)
    }

    /// The enrolment at `exit`: the one there is, or a new one.
    fn enrol(&self, exit: &str, current: &mut Current) -> Result<Enrolled, Box<Status>> {
        if current.exit.as_deref() == Some(exit) {
            if let Some(enrolled) = &current.enrolled {
                return Ok(enrolled.clone());
            }
        }
        current.up = false;
        let key = public_key(&self.view.state).map_err(|e| self.fail(e))?;
        let answer = self
            .asker
            .enrol(exit, self.account, &key)
            .map_err(|e| self.fail(e))?;
        info!(%exit, address = answer.address, "enrolled at the edge");
        current.exit = Some(exit.to_owned());
        current.enrolled = Some(answer.clone());
        Ok(answer)
    }

    /// Schizo mode's way: the Tor gateway reaches the exit by its onion.
    fn through_tor(&mut self, exit: &str, enrolled: &Enrolled) -> Result<(), Box<Status>> {
        if enrolled.chain_file().is_none() {
            return Err(self.fail(format!(
                "{exit} has no onion address to reach it through Tor"
            )));
        }
        self.status.via = Some("onion");
        Ok(())
    }

    /// Outside schizo mode: the WireGuard tunnel to the exit's endpoint.
    fn through_tunnel(
        &mut self,
        exit: &str,
        enrolled: &Enrolled,
        current: &mut Current,
    ) -> Result<(), Box<Status>> {
        let Some((host, port)) = enrolled.endpoint_parts() else {
            return Err(self.fail(format!("{exit} gave no endpoint")));
        };
        let addresses = resolve(&host);
        exit_addresses_ok("the exit's endpoint", &addresses, &self.view.nets)
            .map_err(|e| self.fail(e))?;
        if !current.up {
            // IPv4: this machine has no IPv6 of its own (docs/not-done.md).
            let Some(address) = addresses.iter().find(|a| a.is_ipv4()) else {
                return Err(self.fail(format!("{host} has no IPv4 address")));
            };
            tunnel_up(&self.view.state, enrolled, *address, port).map_err(|e| self.fail(e))?;
            current.up = true;
        }
        self.status.via = Some("wireguard");
        Ok(())
    }
}
