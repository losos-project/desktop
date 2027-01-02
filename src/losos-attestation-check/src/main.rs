//! Says whether GitHub attested a release's manifest (docs/releases.md,
//! "Attestations"), and prints the release's tag.
use std::fs;

use losos_attestation::Policy;
use miette::{Context, IntoDiagnostic, Result, bail};

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [
        roots,
        certificates,
        signer,
        kind,
        repository,
        name,
        sha256,
        document,
    ] = arguments.as_slice()
    else {
        bail!(
            "usage: losos-attestation-check ROOTS CERTIFICATES SIGNER KIND REPOSITORY NAME SHA256 ATTESTATION"
        );
    };
    let read = |path: &String| fs::read(path).into_diagnostic().wrap_err(path.clone());
    let text = |path: &String| {
        fs::read_to_string(path)
            .into_diagnostic()
            .wrap_err(path.clone())
    };
    let tag = Policy::new(&text(roots)?, signer, kind, repository)
        .into_diagnostic()?
        .with_certificates(&text(certificates)?)
        .into_diagnostic()?
        .check(&read(document)?, name, sha256)
        .into_diagnostic()?;
    println!("{tag}");
    Ok(())
}
