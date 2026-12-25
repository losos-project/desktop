//! What the keys answered, as the JSON webauthn.js builds a
//! `PublicKeyCredential` from.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::{json, Map, Value};
use tracing::warn;

use super::request::Args;
use super::Request;

fn encode(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// The new credential, for webauthn.js to build a `PublicKeyCredential`
/// from.
pub(super) fn registered(request: &Request, made: authenticator::RegisterResult) -> String {
    let Args::Create {
        attest, cred_props, ..
    } = &request.args
    else {
        unreachable!("a registration answers a create request");
    };
    let mut att_obj = made.att_obj;
    // What make of key it is stays with the person unless the site asked:
    // "none" is the default, and the specification lets a browser drop it.
    if !attest {
        att_obj.anonymize();
    }
    let auth_data = att_obj.auth_data.to_vec();
    let credential = att_obj.auth_data.credential_data.as_ref();
    let id = credential
        .map(|c| encode(&c.credential_id))
        .unwrap_or_default();
    let (public_key, algorithm) = credential
        .map(|c| {
            (
                c.credential_public_key.der_spki().ok().map(|k| encode(&k)),
                c.credential_public_key.alg as i64,
            )
        })
        .unwrap_or((None, 0));
    let attestation_object = attestation_cbor(&att_obj);
    let mut extensions = Map::new();
    if *cred_props {
        if let Some(props) = made.extensions.cred_props {
            extensions.insert("credProps".into(), json!({ "rk": props.rk }));
        }
    }
    json!({
        "id": id,
        "type": "public-key",
        "authenticatorAttachment": "cross-platform",
        "response": {
            "clientDataJSON": encode(request.client_data_json.as_bytes()),
            "attestationObject": attestation_object,
            "authenticatorData": encode(&auth_data),
            "transports": ["usb"],
            "publicKey": public_key,
            "publicKeyAlgorithm": algorithm,
        },
        "clientExtensionResults": extensions,
    })
    .to_string()
}

/// The attestation object as CBOR, which the crate's Serialize writes in
/// WebAuthn's layout: fmt, attStmt and authData.
fn attestation_cbor(att_obj: &authenticator::ctap2::attestation::AttestationObject) -> String {
    match serde_cbor::to_vec(att_obj) {
        Ok(bytes) => encode(&bytes),
        Err(e) => {
            warn!(error = ?e, "cannot encode the attestation object");
            String::new()
        }
    }
}

/// The assertion, for webauthn.js to build a `PublicKeyCredential` from.
pub(super) fn signed_in(request: &Request, signed: authenticator::SignResult) -> String {
    let assertion = signed.assertion;
    // A key asked with an allow list of one may leave out which credential
    // it used; then it is that one.
    let id = assertion
        .credentials
        .as_ref()
        .map(|c| c.id.clone())
        .or_else(|| match &request.args {
            Args::Get { allow, .. } if allow.len() == 1 => Some(allow[0].clone()),
            _ => None,
        })
        .unwrap_or_default();
    let mut extensions = Map::new();
    if let Some(used) = signed.extensions.app_id {
        extensions.insert("appid".into(), Value::from(used));
    }
    json!({
        "id": encode(&id),
        "type": "public-key",
        "authenticatorAttachment": "cross-platform",
        "response": {
            "clientDataJSON": encode(request.client_data_json.as_bytes()),
            "authenticatorData": encode(&assertion.auth_data.to_vec()),
            "signature": encode(&assertion.signature),
            "userHandle": assertion.user.as_ref().map(|u| encode(&u.id)),
        },
        "clientExtensionResults": extensions,
    })
    .to_string()
}
