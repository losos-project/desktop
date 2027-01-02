//! GitHub's attestation in the Windows installer, with the real one that
//! losos-attestation's own tests use, and that release's manifest.
use std::cell::RefCell;

use losos_windows_installer::attestation::Attestation;
use miette::miette;

/// Settings as nixos/modules/windows-installer.nix writes them.
fn settings() -> Vec<u8> {
    let root = include_str!("../../losos-attestation/tests/data/root.crt");
    serde_json::json!({
        "roots": root,
        "certificates": include_str!("../../losos-attestation/tests/data/certificates.crt"),
        "signer": "https://dotcom.releases.github.com",
        "kind": "https://in-toto.io/attestation/release/",
        "repository": "1375977113",
        "manifest": "SHA256SUMS-x86_64",
        "addresses": ["https://site.example/{digest}.json", "https://api.example/sha256:{digest}"],
    })
    .to_string()
    .into_bytes()
}

fn manifest() -> &'static [u8] {
    include_bytes!("../../losos-attestation/tests/data/SHA256SUMS")
}

#[test]
fn githubs_attestation_is_taken_from_the_first_address_that_has_it() {
    let asked = RefCell::new(Vec::new());
    let attestation = Attestation::parse(&settings()).unwrap();
    let answer = |address: &str| {
        asked.borrow_mut().push(address.to_owned());
        if address.contains("site.example") {
            return Err(miette!("down"));
        }
        let document = include_bytes!("../../losos-attestation/tests/data/attestation.json");
        Ok(document.to_vec())
    };
    attestation.check(manifest(), answer).unwrap();
    let digest = "16ab4cdc71113ccc7cbad2e02a9861b21baf6464e03df14769738cc452dba426";
    let addresses = [
        format!("https://site.example/{digest}.json"),
        format!("https://api.example/sha256:{digest}"),
    ];
    assert_eq!(asked.borrow().as_slice(), addresses);
    // The same answer about another manifest.
    assert!(attestation.check(b"other", answer).is_err());
}

#[test]
fn a_release_without_one_is_refused() {
    let attestation = Attestation::parse(&settings()).unwrap();
    for answer in ["", r#"{"attestations":[]}"#] {
        let refused = attestation.check(manifest(), |_| Ok(answer.as_bytes().to_vec()));
        assert!(refused.is_err());
    }
    assert!(
        attestation
            .check(manifest(), |_| Err(miette!("down")))
            .is_err()
    );
}

#[test]
fn settings_without_a_root_are_refused() {
    assert!(Attestation::parse(b"{}").is_err());
    let text = String::from_utf8(settings()).unwrap();
    let text = text.replace("BEGIN CERTIFICATE", "BEGIN NOTHING");
    assert!(Attestation::parse(text.as_bytes()).is_err());
}
