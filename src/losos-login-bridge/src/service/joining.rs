//! Joining this computer to a box, and keeping what the box gave it.

use std::{io::Write, path::Path};

use serde_json::{json, Value};

use super::{JoinRequest, Joining};
use crate::{
    join::{self, Joined, Way, BOX_ADMINS},
    login::{Outcome, Session},
    tls, Error,
};

/// Joins this computer to `request.host` and writes `joined_file`.
pub fn join(request: &JoinRequest, joined_file: &Path) -> Joining {
    let host = request
        .host
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if !join::dns_name(&host) {
        return Joining::failed(format!("{host} is not a box's name"));
    }
    let pem = match tls::fetch_certificate(&host) {
        Ok(pem) => pem,
        Err(e) => return Joining::failed(e.message),
    };
    let der = tls::pem_to_der(&pem).unwrap_or_default();
    let shown = tls::fingerprint(&der);
    if normalize_fingerprint(&request.fingerprint) != normalize_fingerprint(&shown) {
        return Joining::failed(format!(
            "{host}'s certificate is now {shown}, not the one you compared. Look at the box's pages again."
        ));
    }
    let way = Way::Local {
        host: host.clone(),
        certificate: der,
    };
    let mut asked = false;
    let mut code = |_: &str| {
        asked = true;
        request.code.clone()
    };
    let (session, person) = match Session::open(&way, &request.user, &request.password, &mut code) {
        Ok(signed_in) => signed_in,
        Err(Outcome::Refused(why)) => {
            return Joining::Failed {
                need_code: asked && request.code.is_none(),
                error: why,
            }
        }
        Err(Outcome::Unreachable(why)) => {
            return Joining::failed(format!("LosOS Login at {host} did not answer: {why}"))
        }
        Err(Outcome::Accepted(_)) => unreachable!("open returns a person as Ok"),
    };
    if !person.groups.iter().any(|g| g == BOX_ADMINS) {
        return Joining::failed(format!(
            "{} does not administer {host}; one of its administrators joins computers to it.",
            person.name
        ));
    }
    let edge = match session.get_json("/api/edge") {
        Ok(edge) => edge,
        Err(e) => return Joining::failed(format!("{host} did not say which edge it uses: {e}")),
    };
    let Some(gateway) = join::gateway_from_edge(&edge).filter(|_| join::is_local_gateway(&edge))
    else {
        return Joining::failed(format!(
            "{host} is not behind an edge gateway on this network. Set one up beside it first (LosOS handbook, Edge federation)."
        ));
    };
    let joined = Joined {
        realm: join::realm(&gateway, &host),
        host,
        certificate: pem,
        public_name: request
            .public_name
            .as_deref()
            .map(|n| n.trim().trim_end_matches('.').to_ascii_lowercase())
            .filter(|n| join::dns_name(n)),
        gateway,
        admin_groups: if request.admin_groups.is_empty() {
            vec![BOX_ADMINS.to_owned()]
        } else {
            request.admin_groups.clone()
        },
        joined_by: person.name,
        joined_at: join::now(),
    };
    // The token the computer reads the people list with between logins
    // (crate::sync), made by the box for this administrator's request.
    let device = device_name();
    let token = match session.post_json("/api/devices/directory", &json!({ "device": device })) {
        Ok(Some(answer)) => match answer.get("token").and_then(Value::as_str) {
            Some(token) => Some(token.to_owned()),
            None => return Joining::failed(format!("{} gave this computer no token", joined.host)),
        },
        Ok(None) => None,
        Err(e) => {
            return Joining::failed(format!(
                "{} did not join this computer to its people list: {e}",
                joined.host
            ))
        }
    };
    let token_file = joined_file.with_file_name("directory-token");
    let saved = match &token {
        Some(token) => write_secret(&token_file, token),
        None => match std::fs::remove_file(&token_file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        },
    };
    if let Err(e) = saved.and_then(|()| joined.save(joined_file)) {
        return Joining::failed(e.message);
    }
    Joining::Joined {
        joined: Box::new(joined),
        directory: token.is_some(),
    }
}

/// This computer's name as the box lists it: the host name, with anything
/// the box does not take in a device name (`validate_device`) left out.
fn device_name() -> String {
    let name: String = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_'))
        .take(48)
        .collect();
    if name.is_empty() {
        "losos-desktop".to_owned()
    } else {
        name
    }
}

/// Writes `secret` to `path`, 0600 from the start, and renames it in.
fn write_secret(path: &Path, secret: &str) -> Result<(), Error> {
    use std::os::unix::fs::OpenOptionsExt;
    let partial = path.with_extension("partial");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&partial)?;
    file.write_all(secret.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&partial, path)?;
    Ok(())
}

/// Fingerprints compare without their colons and case.
pub fn normalize_fingerprint(f: &str) -> String {
    f.chars()
        .filter(char::is_ascii_hexdigit)
        .collect::<String>()
        .to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_fingerprints_as_people_type_them() {
        assert_eq!(normalize_fingerprint("ab:cd:0f"), "ABCD0F");
        assert_eq!(normalize_fingerprint(" AB CD 0F "), "ABCD0F");
    }
}
