//! The box's certificate: fetching it when the box is chosen, reading it,
//! and spelling its fingerprint.

use base64::Engine;
use sha2::{Digest, Sha256};

use super::{plain, Route};
use crate::Error;

/// The DER of the first certificate in `pem`.
#[must_use]
pub fn pem_to_der(pem: &str) -> Option<Vec<u8>> {
    let body = pem
        .split("-----BEGIN CERTIFICATE-----")
        .nth(1)?
        .split("-----END CERTIFICATE-----")
        .next()?;
    let b64: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(b64).ok()
}

/// A certificate's SHA-256 fingerprint as `openssl x509 -fingerprint
/// -sha256` and so the box's wizard spell it: `AB:CD:…`.
#[must_use]
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Fetches the box's certificate over plain HTTP, through `route`.
///
/// # Errors
/// When the box cannot be reached, sends no certificate, or states another
/// fingerprint.
pub fn fetch_certificate(route: &Route) -> Result<String, Error> {
    // Both answers come unauthenticated; matching each other only rules out a
    // truncated or mixed-up one, and the fingerprint is shown so the person
    // can compare it with the box's own pages.
    let agent = plain(route);
    let base = format!("http://{}", route.name);
    let pem = agent
        .get(&format!("{base}/setup/losos-ca.crt"))
        .call()?
        .into_string()?;
    let der = pem_to_der(&pem).ok_or_else(|| {
        Error::new(format!(
            "{} answered /setup/losos-ca.crt with no certificate: is it a LosOS box?",
            route.name
        ))
    })?;
    let state: serde_json::Value = agent
        .get(&format!("{base}/setup/state.json"))
        .call()?
        .into_json()?;
    let stated = state
        .pointer("/certificate/fingerprint")
        .and_then(|f| f.as_str())
        .and_then(|f| f.strip_prefix("sha256:"))
        .map(|hex| hex.replace(':', "").to_ascii_uppercase());
    let ours = fingerprint(&der).replace(':', "");
    if stated.as_deref() != Some(ours.as_str()) {
        return Err(Error::new(format!(
            "The certificate {} sent does not match the fingerprint it states.",
            route.name
        )));
    }
    Ok(pem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_a_fingerprint_as_openssl_does() {
        let pem = "-----BEGIN CERTIFICATE-----\nAAEC\nAw==\n-----END CERTIFICATE-----\n";
        let der = pem_to_der(pem).unwrap();
        assert_eq!(der, [0, 1, 2, 3]);
        assert_eq!(
            fingerprint(&der),
            "05:4E:DE:C1:D0:21:1F:62:4F:ED:0C:BC:A9:D4:F9:40:0B:0E:49:1C:43:74:2A:F2:C5:B0:AB:EB:F0:C9:90:D8"
        );
    }
}
