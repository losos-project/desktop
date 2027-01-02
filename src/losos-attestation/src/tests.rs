//! Against the real attestation of yearly-20270101T0815, and the
//! certificates GitHub published that day.
use alloc::format;
use alloc::string::{String, ToString};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::Value;

use crate::{Policy, Refusal};

mod real;

use real::Real;

fn policy() -> Policy {
    Policy::new(
        Real::Root.text(),
        Real::Signer.text(),
        Real::Kind.text(),
        Real::Repository.text(),
    )
    .and_then(|policy| policy.with_certificates(Real::Certificates.text()))
    .unwrap()
}

fn check(document: &str) -> Result<String, Refusal> {
    policy().check(
        document.as_bytes(),
        Real::Manifest.text(),
        Real::Sha256.text(),
    )
}

/// The attestation with the base64 at `path` of its bundle changed.
fn changed(path: &str, change: impl Fn(&mut [u8])) -> String {
    let mut document: Value = serde_json::from_str(Real::Attestation.text()).unwrap();
    let field = document
        .pointer_mut(&format!("/attestations/0/bundle/{path}"))
        .unwrap();
    let mut bytes = BASE64_STANDARD.decode(field.as_str().unwrap()).unwrap();
    change(&mut bytes);
    *field = Value::String(BASE64_STANDARD.encode(bytes));
    document.to_string()
}

fn swap(bytes: &mut [u8], from: &str, to: &str) {
    let at = bytes
        .windows(from.len())
        .position(|window| window == from.as_bytes())
        .unwrap();
    bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
}

#[test]
fn takes_githubs_attestation() {
    assert_eq!(
        check(Real::Attestation.text()).unwrap(),
        "yearly-20270101T0815"
    );
}

#[test]
fn takes_certificates_that_come_with_it() {
    let mut document: Value = serde_json::from_str(Real::Attestation.text()).unwrap();
    document["certificates"] = Real::Certificates.text().into();
    let bare = Policy::new(
        Real::Root.text(),
        Real::Signer.text(),
        Real::Kind.text(),
        Real::Repository.text(),
    )
    .unwrap();
    let read = |document: &str| {
        bare.check(
            document.as_bytes(),
            Real::Manifest.text(),
            Real::Sha256.text(),
        )
    };
    assert!(read(&document.to_string()).is_ok());
    assert_eq!(read(Real::Attestation.text()), Err(Refusal::Time));
}

#[test]
fn refuses_a_changed_statement() {
    let other = "0".repeat(Real::Sha256.text().len());
    let document = changed("dsseEnvelope/payload", |bytes| {
        swap(bytes, Real::Sha256.text(), &other);
    });
    assert_eq!(check(&document), Err(Refusal::Signer));
    let forged = policy().check(document.as_bytes(), Real::Manifest.text(), &other);
    assert_eq!(forged, Err(Refusal::Signer));
}

#[test]
fn refuses_a_signature_the_timestamp_is_not_about() {
    let document = changed("dsseEnvelope/signatures/0/sig", |bytes| bytes[20] ^= 1);
    assert_eq!(check(&document), Err(Refusal::Time));
}

#[test]
fn refuses_a_changed_timestamp() {
    let path = "verificationMaterial/timestampVerificationData/rfc3161Timestamps/0/signedTimestamp";
    // Another year, which the signed hash of the timestamp's text shows.
    let document = changed(path, |bytes| swap(bytes, "20270102", "20280102"));
    assert_eq!(check(&document), Err(Refusal::Unreadable("timestamp")));
    // The last byte is the authority's signature's.
    let document = changed(path, |bytes| *bytes.last_mut().unwrap() ^= 1);
    assert_eq!(check(&document), Err(Refusal::Time));
}

#[test]
fn refuses_another_releases_files() {
    let policy = policy();
    let other = "0".repeat(Real::Sha256.text().len());
    for (name, sha256) in [
        (Real::Manifest.text(), other.as_str()),
        ("SHA256SUMS", Real::Sha256.text()),
        ("", ""),
    ] {
        let refused = policy.check(Real::Attestation.text().as_bytes(), name, sha256);
        assert_eq!(refused, Err(Refusal::Manifest));
    }
}

#[test]
fn refuses_what_the_policy_does_not_name() {
    let with = |root: &str, signer: &str, kind: &str, repository: &str| {
        Policy::new(root, signer, kind, repository)
            .and_then(|policy| policy.with_certificates(Real::Certificates.text()))
            .and_then(|policy| {
                policy.check(
                    Real::Attestation.text().as_bytes(),
                    Real::Manifest.text(),
                    Real::Sha256.text(),
                )
            })
            .unwrap_err()
    };
    // No certificate but the root may end a chain, whoever it belongs to.
    let (end, other) = ("-----END CERTIFICATE-----\n", Real::Certificates.text());
    let other = &other[..other.find(end).unwrap() + end.len()];
    assert_eq!(
        with(
            other,
            Real::Signer.text(),
            Real::Kind.text(),
            Real::Repository.text()
        ),
        Refusal::Time
    );
    assert_eq!(
        with(
            Real::Root.text(),
            "https://example.org",
            Real::Kind.text(),
            Real::Repository.text()
        ),
        Refusal::Signer
    );
    assert_eq!(
        with(
            Real::Root.text(),
            Real::Signer.text(),
            "https://slsa.dev/",
            Real::Repository.text()
        ),
        Refusal::Kind
    );
    assert_eq!(
        with(
            Real::Root.text(),
            Real::Signer.text(),
            Real::Kind.text(),
            "1"
        ),
        Refusal::Repository
    );
    assert_eq!(
        with(
            "",
            Real::Signer.text(),
            Real::Kind.text(),
            Real::Repository.text()
        ),
        Refusal::Unreadable("root certificate")
    );
}

#[test]
fn says_when_there_is_none() {
    for document in ["{}", r#"{"attestations":[]}"#] {
        assert_eq!(check(document), Err(Refusal::Missing));
    }
    for document in ["", "<html>", r#"{"attestations":[{}]}"#] {
        assert_eq!(check(document), Err(Refusal::Unreadable("format")));
    }
}
