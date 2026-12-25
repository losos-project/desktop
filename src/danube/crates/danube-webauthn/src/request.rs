//! A site's request, checked against the tab it came from, and the client
//! data the key signs.

mod options;

use std::time::Duration;

use authenticator::crypto::COSEAlgorithm;
use authenticator::ctap2::server::{
    PublicKeyCredentialUserEntity, ResidentKeyRequirement, UserVerificationRequirement,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::Value;

use super::origin::{origin_of, rp_id_allowed};
use super::{Op, Refusal};
use options::{b64, create, get, timeout};

/// A request the engine has checked: everything the key is asked, with
/// the client data it signs.
#[derive(Debug)]
pub struct Request {
    pub op: Op,
    /// The origin, from the tab's address.
    pub origin: String,
    pub rp_id: String,
    pub client_data_json: String,
    pub timeout: Duration,
    pub(super) args: Args,
}

#[derive(Debug)]
pub(super) enum Args {
    Create {
        rp_name: Option<String>,
        user: PublicKeyCredentialUserEntity,
        algorithms: Vec<COSEAlgorithm>,
        exclude: Vec<Vec<u8>>,
        resident_key: ResidentKeyRequirement,
        user_verification: UserVerificationRequirement,
        /// Keep the key's attestation, which says what make of key it is.
        attest: bool,
        cred_props: bool,
    },
    Get {
        allow: Vec<Vec<u8>>,
        user_verification: UserVerificationRequirement,
        app_id: Option<String>,
    },
}

/// The client data the key signs a hash of, as the specification
/// serialises it: its members in this order, with `crossOrigin` false
/// because only a top frame can ask.
fn client_data_json(op: Op, challenge: &[u8], origin: &str) -> String {
    format!(
        "{{\"type\":{},\"challenge\":{},\"origin\":{},\"crossOrigin\":false}}",
        Value::from(op.client_data_type()),
        Value::from(URL_SAFE_NO_PAD.encode(challenge)),
        Value::from(origin),
    )
}

/// Checks the bridge's `message` from the tab whose address is `uri`.
/// `message` is `{"op": "create"|"get", "origin": ..., "publicKey": {...}}`
/// with every buffer in base64url; the origin it names must be the tab's.
///
/// # Errors
/// The refusal to show the page when the request may not be made.
pub fn parse(message: &str, uri: &str) -> Result<Request, Refusal> {
    let message: Value = serde_json::from_str(message)
        .map_err(|_| Refusal::new("TypeError", "The request is not JSON."))?;
    let op = match message.get("op").and_then(Value::as_str) {
        Some("create") => Op::Create,
        Some("get") => Op::Get,
        _ => {
            return Err(Refusal::not_supported(
                "Only public key credentials are supported.",
            ))
        }
    };
    let (origin, host) = origin_of(uri)
        .ok_or_else(|| Refusal::security("Security keys need a page served over HTTPS."))?;
    // The bridge says which page it ran in. The tab may have moved on since,
    // and then the request is not this page's to make.
    if message.get("origin").and_then(Value::as_str) != Some(origin.as_str()) {
        return Err(Refusal::not_allowed("The page changed while it asked."));
    }
    let options = message
        .get("publicKey")
        .and_then(Value::as_object)
        .ok_or_else(|| Refusal::not_supported("Only public key credentials are supported."))?;
    let challenge = b64(options.get("challenge"), "The challenge")?;
    let timeout = timeout(options);

    let (rp_id, args) = match op {
        Op::Create => create(options, &host)?,
        Op::Get => get(options, &host)?,
    };
    if !rp_id_allowed(&rp_id, &host) {
        return Err(Refusal::security(format!(
            "{rp_id} is not a domain this page may use."
        )));
    }
    Ok(Request {
        op,
        client_data_json: client_data_json(op, &challenge, &origin),
        origin,
        rp_id: rp_id.to_ascii_lowercase(),
        timeout,
        args,
    })
}

#[cfg(test)]
mod tests;
