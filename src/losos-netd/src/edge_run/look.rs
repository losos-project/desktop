//! One look for an edge: the rule's choice, its exit, the enrolment and the
//! tunnel.

use std::time::{SystemTime, UNIX_EPOCH};

use losos_edge_path::{
    assemble_with, bracketed_host, choose_path, host_of, parse_described, Described, PathRule,
    Source,
};
use losos_netd::edge::{exit_addresses_ok, exit_url, Account, Enrolled, Status};
use tracing::info;

use super::ask::{agent, refusal, resolve};
use super::browse::browse;
use super::tunnel::{public_key, tunnel_up};
use super::{Current, View};

/// One look: the rule's edge, its exit, the enrolment and the tunnel.
pub(super) fn look(
    view: &View,
    account: &Account,
    current: &mut Current,
) -> Result<Status, Box<Status>> {
    let agent = agent(view)?;
    let get = |url: &str| -> Option<String> {
        agent
            .get(url)
            .call()
            .ok()
            .and_then(|mut r| r.body_mut().read_to_string().ok())
    };
    let answered = |url: &str| get(&format!("{url}/health")).is_some();
    let describe = |url: &str| -> Option<Described> {
        parse_described(&get(&format!("{url}/cluster/secondary"))?)
    };

    // No LAN in schizo mode: nothing of the PC's reaches it.
    let adverts = (!view.schizo).then(|| browse(&view.cards));
    // The rule takes only an edge it could tunnel to; the configured one's
    // endpoint is not this machine's business, so any will do.
    let configured_tunnel = account
        .url
        .as_deref()
        .map(|u| format!("{}:443", bracketed_host(u)));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let found = assemble_with(
        adverts.as_deref(),
        account.url.as_deref(),
        configured_tunnel.as_deref(),
        answered,
        describe,
        |_| None,
        now,
    );
    let chosen = choose_path(
        &found.edges,
        &PathRule {
            current: current.path.as_deref(),
            seed: &account.id,
            ..PathRule::default()
        },
    );
    let Some(path) = chosen.path else {
        return Err(Box::new(Status {
            state: if current.up { "blocked" } else { "searching" },
            reason: Some(match &account.url {
                Some(u) => format!("no edge answered, not even {u}"),
                None => "no edge answered on this network, and none is set".to_owned(),
            }),
            ..Status::default()
        }));
    };
    current.path = Some(path.url.clone());
    let mut status = Status {
        state: "searching",
        edge: Some(path.url.clone()),
        source: Some(match path.source {
            Source::Lan => "lan",
            Source::Configured => "configured",
        }),
        tier: Some(path.tier.as_str()),
        ..Status::default()
    };
    let fail = |status: &Status, reason: String| {
        Box::new(Status {
            state: "blocked",
            reason: Some(reason),
            ..status.clone()
        })
    };

    let officials: Vec<String> = describe(&path.url)
        .map(|d| d.officials.into_iter().map(|o| o.url).collect())
        .unwrap_or_default();
    let officials: Vec<String> = officials.into_iter().filter(|u| answered(u)).collect();
    let Some(exit) = exit_url(&path, &officials, &account.id) else {
        return Err(fail(
            &status,
            format!(
                "{} is a gateway that lists no edge on the internet",
                path.url
            ),
        ));
    };
    status.exit = Some(exit.clone());
    // Through Tor every name resolves to Tor's own stand-in, so what the
    // exit is is the rule's word: an edge on the internet, never a gateway.
    if !view.schizo {
        exit_addresses_ok("the exit", &resolve(&host_of(&exit)), &view.nets)
            .map_err(|e| fail(&status, e))?;
    }

    if current.exit.as_deref() != Some(exit.as_str()) || current.enrolled.is_none() {
        current.up = false;
        let key = public_key(&view.state).map_err(|e| fail(&status, e))?;
        let answer = agent
            .post(&format!("{exit}/exit"))
            .send_json(serde_json::json!({
                "appliance_id": account.id,
                "token": account.token,
                "public_key": key,
            }))
            .map_err(|e| fail(&status, refusal(&exit, e)))?
            .body_mut()
            .read_json::<Enrolled>()
            .map_err(|e| fail(&status, format!("{exit} answered something else: {e}")))?;
        info!(%exit, address = answer.address, "enrolled at the edge");
        current.exit = Some(exit.clone());
        current.enrolled = Some(answer);
    }
    let enrolled = current.enrolled.clone().expect("enrolled above");

    if view.schizo {
        if enrolled.chain_file().is_none() {
            return Err(fail(
                &status,
                format!("{exit} has no onion address to reach it through Tor"),
            ));
        }
        status.state = "up";
        status.via = Some("onion");
        return Ok(status);
    }

    let Some((host, port)) = enrolled.endpoint_parts() else {
        return Err(fail(&status, format!("{exit} gave no endpoint")));
    };
    let addresses = resolve(&host);
    exit_addresses_ok("the exit's endpoint", &addresses, &view.nets)
        .map_err(|e| fail(&status, e))?;
    if !current.up {
        // IPv4: this machine has no IPv6 of its own (docs/not-done.md).
        let Some(address) = addresses.iter().find(|a| a.is_ipv4()) else {
            return Err(fail(&status, format!("{host} has no IPv4 address")));
        };
        tunnel_up(&view.state, &enrolled, *address, port).map_err(|e| fail(&status, e))?;
        current.up = true;
    }
    status.state = "up";
    status.via = Some("wireguard");
    Ok(status)
}
