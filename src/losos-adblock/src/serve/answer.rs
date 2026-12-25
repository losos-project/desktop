//! The answer to one query: blocked, from an encrypted server, or from the
//! network's.

use std::time::{Duration, Instant};

use tracing::{debug, info};

use super::forward::forward;
use super::local::is_local;
use super::state::{refresh_upstreams, Shared};
use crate::rules::Verdict;
use crate::{dns, portal};

/// The least time between two readings of the upstreams forced by a query
/// none of them answered, so a network that is down is not asked about on
/// every query.
const REFRESH_GAP: Duration = Duration::from_secs(2);

/// How long names go to the network's server once a captive portal was
/// found, before encrypted DNS is tried again: long enough to sign in
/// without a check on every query, short enough that a portal faked by the
/// network sees little.
const PORTAL_FOR: Duration = Duration::from_secs(30);
/// The least time between two portal checks, so a network that is down
/// is not checked on every query.
const PORTAL_CHECK_GAP: Duration = Duration::from_secs(10);

/// Whether a captive portal is in the way of encrypted DNS: one found
/// lately, or found now by a check, unless one ran within the gap.
fn behind_portal(shared: &Shared) -> bool {
    if shared.switch.overridden() {
        return false;
    }
    let now = Instant::now();
    if shared
        .portal_until
        .lock()
        .ok()
        .and_then(|u| *u)
        .is_some_and(|until| now < until)
    {
        return true;
    }
    {
        let Ok(mut checked) = shared.portal_checked.try_lock() else {
            // Another worker is checking.
            return false;
        };
        if checked.is_some_and(|at| now.duration_since(at) < PORTAL_CHECK_GAP) {
            return false;
        }
        *checked = Some(now);
    }
    let upstreams = match shared.state.read() {
        Ok(state) => state.upstreams.clone(),
        Err(_) => return false,
    };
    let network = portal::check(&upstreams);
    info!(
        ?network,
        "encrypted DNS failed; checked for a captive portal"
    );
    let portal = network == portal::Network::Portal;
    if portal {
        if let Ok(mut until) = shared.portal_until.lock() {
            *until = Some(now + PORTAL_FOR);
        }
    }
    portal
}

/// Answers `query`: blocked here, forwarded, or a SERVFAIL. When no
/// upstream answers, the network may have changed since they were read, so
/// they are read again and tried once more.
pub(super) fn answer(shared: &Shared, query: &[u8], tcp: bool) -> Option<Vec<u8>> {
    let encrypted = {
        let state = shared.state.read().ok()?;
        let question = dns::question(query);
        if let Some(question) = &question {
            if let Verdict::Blocked(rule) = state.blocklist.verdict(&question.name) {
                debug!(name = %question.name, %rule, "blocked");
                return Some(dns::blocked(query, question));
            }
        }
        match &state.encrypted {
            // Read afresh: the state may be a second behind the mark.
            _ if shared.switch.overridden() => None,
            // Local names go to the network's server; so does the portal
            // check's own name unless strict, so Danube's sign-in window
            // can find a portal that lets DNS through (docs/danube.md).
            Some(encrypted)
                if !question.as_ref().is_some_and(|q| {
                    is_local(&q.name) || (!encrypted.strict && q.name == portal::CHECK_HOST)
                }) =>
            {
                Some((encrypted.servers.clone(), encrypted.strict))
            }
            _ => None,
        }
    };
    if let Some((mut servers, strict)) = encrypted {
        let portal_now = !strict
            && shared
                .portal_until
                .lock()
                .ok()
                .and_then(|u| *u)
                .is_some_and(|until| Instant::now() < until);
        if !portal_now {
            // In the order given, except that one that failed lately waits
            // until the rest have been tried.
            servers.sort_by_key(|server| server.resting());
            for server in &servers {
                match server.ask(query) {
                    Ok(reply) => {
                        if let Ok(mut until) = shared.portal_until.lock() {
                            *until = None;
                        }
                        return Some(reply);
                    }
                    Err(error) => debug!(url = %server.url, %error, "encrypted upstream failed"),
                }
            }
            if strict || !behind_portal(shared) {
                return dns::servfail(query);
            }
        }
        debug!("behind a captive portal; asking the network's server");
    }
    if let Some(reply) = forward(shared, query, tcp) {
        return Some(reply);
    }
    if refresh_upstreams(shared, REFRESH_GAP) {
        if let Some(reply) = forward(shared, query, tcp) {
            return Some(reply);
        }
    }
    dns::servfail(query)
}
