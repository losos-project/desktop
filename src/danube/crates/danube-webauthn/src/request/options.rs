//! The members of a request's `publicKey` options, read as the
//! specification has them, defaults and all.

use std::time::Duration;

use authenticator::crypto::COSEAlgorithm;
use authenticator::ctap2::server::{
    PublicKeyCredentialUserEntity, ResidentKeyRequirement, UserVerificationRequirement,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::{Map, Value};

use super::super::origin::{origin_of, same_site};
use super::super::Refusal;
use super::Args;

/// How long a key is waited for when the site does not say, and the
/// bounds on what it may say: the specification's recommendation, and room
/// to find a key in a bag.
pub(super) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);
pub(super) const MIN_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_TIMEOUT: Duration = Duration::from_secs(600);

pub(super) fn b64(value: Option<&Value>, what: &str) -> Result<Vec<u8>, Refusal> {
    let text = value
        .and_then(Value::as_str)
        .ok_or_else(|| Refusal::new("TypeError", format!("{what} is missing")))?;
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| Refusal::new("TypeError", format!("{what} is not base64url")))
}

fn credential_ids(list: Option<&Value>) -> Result<Vec<Vec<u8>>, Refusal> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|c| {
            c.get("type")
                .and_then(Value::as_str)
                .unwrap_or("public-key")
                == "public-key"
        })
        .map(|c| b64(c.get("id"), "a credential's id"))
        .collect()
}

fn user_verification(value: Option<&Value>) -> UserVerificationRequirement {
    match value.and_then(Value::as_str) {
        Some("required") => UserVerificationRequirement::Required,
        Some("discouraged") => UserVerificationRequirement::Discouraged,
        _ => UserVerificationRequirement::Preferred,
    }
}

pub(super) fn timeout(options: &Map<String, Value>) -> Duration {
    options
        .get("timeout")
        .and_then(Value::as_u64)
        .map(Duration::from_millis)
        .unwrap_or(DEFAULT_TIMEOUT)
        .clamp(MIN_TIMEOUT, MAX_TIMEOUT)
}

/// What registering a key takes: the relying party's ID, and the rest.
pub(super) fn create(options: &Map<String, Value>, host: &str) -> Result<(String, Args), Refusal> {
    let rp = options.get("rp").and_then(Value::as_object);
    let rp_id = rp
        .and_then(|rp| rp.get("id"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| host.to_owned());
    let user = options
        .get("user")
        .and_then(Value::as_object)
        .ok_or_else(|| Refusal::new("TypeError", "The user is missing."))?;
    let user = PublicKeyCredentialUserEntity {
        id: b64(user.get("id"), "The user's id")?,
        name: user.get("name").and_then(Value::as_str).map(str::to_owned),
        display_name: user
            .get("displayName")
            .and_then(Value::as_str)
            .map(str::to_owned),
    };
    if user.id.is_empty() || user.id.len() > 64 {
        return Err(Refusal::new(
            "TypeError",
            "The user's id must be 1 to 64 bytes.",
        ));
    }
    // An empty list means the two the specification names.
    let mut algorithms: Vec<COSEAlgorithm> = options
        .get("pubKeyCredParams")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|p| p.get("type").and_then(Value::as_str) == Some("public-key"))
        .filter_map(|p| p.get("alg").and_then(Value::as_i64))
        .filter_map(|alg| COSEAlgorithm::try_from(alg).ok())
        .collect();
    if algorithms.is_empty() {
        if options
            .get("pubKeyCredParams")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
        {
            return Err(Refusal::not_supported(
                "None of the algorithms is supported.",
            ));
        }
        algorithms = vec![COSEAlgorithm::ES256, COSEAlgorithm::RS256];
    }
    let selection = options
        .get("authenticatorSelection")
        .and_then(Value::as_object);
    let resident_key = match selection
        .and_then(|s| s.get("residentKey"))
        .and_then(Value::as_str)
    {
        Some("required") => ResidentKeyRequirement::Required,
        Some("preferred") => ResidentKeyRequirement::Preferred,
        Some(_) => ResidentKeyRequirement::Discouraged,
        // Level 1's boolean, which the specification still honours.
        None if selection
            .and_then(|s| s.get("requireResidentKey"))
            .and_then(Value::as_bool)
            == Some(true) =>
        {
            ResidentKeyRequirement::Required
        }
        None => ResidentKeyRequirement::Discouraged,
    };
    if selection
        .and_then(|s| s.get("authenticatorAttachment"))
        .and_then(Value::as_str)
        == Some("platform")
    {
        // There is no key built into the computer to use.
        return Err(Refusal::not_allowed(
            "This computer has no built-in authenticator.",
        ));
    }
    let args = Args::Create {
        rp_name: rp
            .and_then(|rp| rp.get("name"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        user,
        algorithms,
        exclude: credential_ids(options.get("excludeCredentials"))?,
        resident_key,
        user_verification: user_verification(selection.and_then(|s| s.get("userVerification"))),
        attest: matches!(
            options.get("attestation").and_then(Value::as_str),
            Some("direct" | "enterprise")
        ),
        cred_props: options
            .get("extensions")
            .and_then(|e| e.get("credProps"))
            .and_then(Value::as_bool)
            == Some(true),
    };
    Ok((rp_id, args))
}

/// What signing in with a key takes: the relying party's ID, and the rest.
pub(super) fn get(options: &Map<String, Value>, host: &str) -> Result<(String, Args), Refusal> {
    let rp_id = options
        .get("rpId")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| host.to_owned());
    // FIDO U2F's AppID, for a key registered before WebAuthn: only
    // one under the same site, which is as far as the FIDO facet
    // rules ever let a site go.
    let app_id = options
        .get("extensions")
        .and_then(|e| e.get("appid"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    if let Some(app_id) = &app_id {
        let allowed = app_id.starts_with("https://")
            && origin_of(app_id).is_some_and(|(_, app_host)| same_site(&app_host, host));
        if !allowed {
            return Err(Refusal::security("The AppID is not this site's."));
        }
    }
    let args = Args::Get {
        allow: credential_ids(options.get("allowCredentials"))?,
        user_verification: user_verification(options.get("userVerification")),
        app_id,
    };
    Ok((rp_id, args))
}
