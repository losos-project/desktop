//! Joining this computer to a box, and keeping what the box gave it.

use std::path::Path;

use super::{JoinRequest, Joining};
use crate::{
    join::{self, Gateway, Joined, Way, BOX_ADMINS},
    login::{Outcome, Person, Session},
    tls,
};

mod token;

use token::{directory_token, keep_token};

/// Joins this computer to `request.host` and writes `joined_file`.
#[must_use]
pub fn join(request: &JoinRequest, joined_file: &Path) -> Joining {
    request
        .carry_out(joined_file)
        .unwrap_or_else(|failed| failed)
}

/// The box's certificate, as it came and as DER.
struct Certificate {
    pem: String,
    der: Vec<u8>,
}

impl JoinRequest {
    /// Joins, or says why not as [`Joining::Failed`].
    fn carry_out(&self, joined_file: &Path) -> Result<Joining, Joining> {
        let host = normalize_host(&self.host);
        if !join::dns_name(&host) {
            return Err(Joining::failed(format!("{host} is not a box's name")));
        }
        let certificate = self.compared_certificate(&host)?;
        let (session, person) = self.sign_in(&host, certificate.der)?;
        let gateway = local_gateway(&session, &host)?;
        let joined = Joined {
            realm: join::realm(&gateway, &host),
            host,
            certificate: certificate.pem,
            public_name: self
                .public_name
                .as_deref()
                .map(normalize_host)
                .filter(|n| join::dns_name(n)),
            gateway,
            admin_groups: if self.admin_groups.is_empty() {
                vec![BOX_ADMINS.to_owned()]
            } else {
                self.admin_groups.clone()
            },
            joined_by: person.name,
            joined_at: join::now(),
        };
        let token = directory_token(&session, &joined.host)?;
        keep_token(
            &joined_file.with_file_name("directory-token"),
            token.as_deref(),
        )
        .and_then(|()| joined.save(joined_file))
        .map_err(|e| Joining::failed(e.message))?;
        Ok(Joining::Joined {
            joined: Box::new(joined),
            directory: token.is_some(),
        })
    }

    /// The certificate `host` has now, if it is the one the administrator
    /// compared with the box's pages.
    fn compared_certificate(&self, host: &str) -> Result<Certificate, Joining> {
        let pem = tls::fetch_certificate(host).map_err(|e| Joining::failed(e.message))?;
        let der = tls::pem_to_der(&pem).unwrap_or_default();
        let shown = tls::fingerprint(&der);
        if normalize_fingerprint(&self.fingerprint) != normalize_fingerprint(&shown) {
            return Err(Joining::failed(format!(
                "{host}'s certificate is now {shown}, not the one you compared. Look at the box's pages again."
            )));
        }
        Ok(Certificate { pem, der })
    }

    /// Signs in to LosOS Login as one of the box's administrators.
    fn sign_in(&self, host: &str, certificate: Vec<u8>) -> Result<(Session, Person), Joining> {
        let way = Way::Local {
            host: host.to_owned(),
            certificate,
        };
        let mut asked = false;
        let mut code = |_: &str| {
            asked = true;
            self.code.clone()
        };
        let (session, person) = Session::open(&way, &self.user, &self.password, &mut code)
            .map_err(|outcome| match outcome {
                Outcome::Refused(why) => Joining::Failed {
                    need_code: asked && self.code.is_none(),
                    error: why,
                },
                Outcome::Unreachable(why) => {
                    Joining::failed(format!("LosOS Login at {host} did not answer: {why}"))
                }
                Outcome::Accepted(_) => unreachable!("open returns a person as Ok"),
            })?;
        if !person.groups.iter().any(|g| g == BOX_ADMINS) {
            return Err(Joining::failed(format!(
                "{} does not administer {host}; one of its administrators joins computers to it.",
                person.name
            )));
        }
        Ok((session, person))
    }
}

/// A box's name as it is compared and kept: lowercase, without a trailing
/// dot.
fn normalize_host(name: &str) -> String {
    name.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// The edge gateway on this network that the box is behind.
fn local_gateway(session: &Session, host: &str) -> Result<Gateway, Joining> {
    let edge = session
        .get_json("/api/edge")
        .map_err(|e| Joining::failed(format!("{host} did not say which edge it uses: {e}")))?;
    join::gateway_from_edge(&edge)
        .filter(|_| join::is_local_gateway(&edge))
        .ok_or_else(|| {
            Joining::failed(format!(
                "{host} is not behind an edge gateway on this network. Set one up beside it first (LosOS handbook, Edge federation)."
            ))
        })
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
