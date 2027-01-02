//! A Sigstore bundle, version 0.3, as GitHub makes one for a release: a
//! signed statement, the certificate that signed it, and when.
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Deserialize;

use crate::refusal::Refusal;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bundle {
    verification_material: Material,
    dsse_envelope: Envelope,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Material {
    certificate: Certificate,
    timestamp_verification_data: Timestamps,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Certificate {
    raw_bytes: Encoded,
}

#[derive(Debug, Deserialize)]
struct Timestamps {
    #[serde(rename = "rfc3161Timestamps", default)]
    all: Vec<Timestamp>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timestamp {
    signed_timestamp: Encoded,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    payload: Encoded,
    payload_type: String,
    signatures: Vec<Signature>,
}

#[derive(Debug, Deserialize)]
struct Signature {
    sig: Encoded,
}

/// Base64, as JSON carries bytes.
#[derive(Debug, Deserialize)]
struct Encoded(String);

impl Encoded {
    fn decode(&self, part: &'static str) -> Result<Vec<u8>, Refusal> {
        BASE64_STANDARD
            .decode(&self.0)
            .map_err(|_| Refusal::Unreadable(part))
    }
}

impl Bundle {
    /// The certificate of who signed the statement, in DER.
    pub(crate) fn signer(&self) -> Result<Vec<u8>, Refusal> {
        self.verification_material
            .certificate
            .raw_bytes
            .decode("certificate")
    }

    /// The time-stamp authority's answer about [`Self::signature`].
    pub(crate) fn timestamp(&self) -> Result<Vec<u8>, Refusal> {
        match self
            .verification_material
            .timestamp_verification_data
            .all
            .as_slice()
        {
            [one] => one.signed_timestamp.decode("timestamp"),
            _ => Err(Refusal::Unreadable("timestamp")),
        }
    }

    pub(crate) fn signature(&self) -> Result<Vec<u8>, Refusal> {
        match self.dsse_envelope.signatures.as_slice() {
            [one] => one.sig.decode("signature"),
            _ => Err(Refusal::Unreadable("signature")),
        }
    }

    pub(crate) fn statement(&self) -> Result<Vec<u8>, Refusal> {
        self.dsse_envelope.payload.decode("statement")
    }

    /// The bytes the signature is over: DSSE's encoding of `statement`.
    pub(crate) fn signed(&self, statement: &[u8]) -> Vec<u8> {
        let kind = &self.dsse_envelope.payload_type;
        let mut signed = format!("DSSEv1 {} {kind} {} ", kind.len(), statement.len()).into_bytes();
        signed.extend_from_slice(statement);
        signed
    }
}
