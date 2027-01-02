//! Which attestations are taken, and the check itself.
use alloc::borrow::ToOwned;
use alloc::string::String;

use cms::cert::x509::Certificate;
use cms::cert::x509::der::Decode;
use cms::cert::x509::ext::pkix::SubjectAltName;
use cms::cert::x509::ext::pkix::name::GeneralName;
use rustls_pki_types::CertificateDer;

use crate::bundle::Bundle;
use crate::certificates::Certificates;
use crate::document::Document;
use crate::purpose::Purpose;
use crate::refusal::Refusal;
use crate::statement::Statement;
use crate::timestamp::Timestamp;

/// Whose word is taken, by the certificates it leads to, and about which
/// repository, by its number on GitHub.
#[derive(Debug, Clone)]
pub struct Policy {
    certificates: Certificates,
    signer: String,
    kind: String,
    repository: String,
}

impl Policy {
    /// `signer` is the address in the certificate that signs releases, and
    /// `kind` what their statements' type starts with.
    ///
    /// # Errors
    /// When `roots` holds no certificate that can be read.
    pub fn new(roots: &str, signer: &str, kind: &str, repository: &str) -> Result<Self, Refusal> {
        Ok(Self {
            certificates: Certificates::new(roots)?,
            signer: signer.to_owned(),
            kind: kind.to_owned(),
            repository: repository.to_owned(),
        })
    }

    /// Adds certificates, in PEM, that may lie between a signature and a
    /// root. They need not come from a trusted place.
    ///
    /// # Errors
    /// When one cannot be read.
    pub fn with_certificates(mut self, others: &str) -> Result<Self, Refusal> {
        self.certificates = self.certificates.with(others)?;
        Ok(self)
    }

    /// The tag of the release that has a file `name` with the hash `sha256`,
    /// by an attestation in `document`.
    ///
    /// # Errors
    /// When none there is GitHub's, about this repository and this file.
    pub fn check(&self, document: &[u8], name: &str, sha256: &str) -> Result<String, Refusal> {
        let document = Document::parse(document)?;
        let certificates = self.certificates.with(document.certificates())?;
        let mut refusal = Refusal::Missing;
        for bundle in document.bundles() {
            match self.take(bundle, &certificates, name, sha256) {
                Ok(tag) => return Ok(tag),
                Err(why) => refusal = why,
            }
        }
        Err(refusal)
    }

    fn take(
        &self,
        bundle: &Bundle,
        certificates: &Certificates,
        name: &str,
        sha256: &str,
    ) -> Result<String, Refusal> {
        let signature = bundle.signature()?;
        let time = Timestamp::parse(&bundle.timestamp()?)?.of(&signature, certificates)?;
        let certificate = CertificateDer::from(bundle.signer()?);
        let statement = bundle.statement()?;
        let message = bundle.signed(&statement);
        if !self.is_signer(&certificate)
            || !certificates.signed(
                &certificate,
                Purpose::CodeSigning,
                time,
                &message,
                &signature,
            )
        {
            return Err(Refusal::Signer);
        }
        let statement = Statement::parse(&statement)?;
        if !statement.is_of(&self.kind) {
            Err(Refusal::Kind)
        } else if statement.repository() != self.repository {
            Err(Refusal::Repository)
        } else if !statement.names(name, sha256) {
            Err(Refusal::Manifest)
        } else {
            Ok(statement.into_tag())
        }
    }

    /// Whether the certificate is for [`Self::signer`] and nothing else. The
    /// same authority signs for others.
    fn is_signer(&self, certificate: &[u8]) -> bool {
        let names = Certificate::from_der(certificate)
            .and_then(|read| read.tbs_certificate.get::<SubjectAltName>());
        matches!(
            names,
            Ok(Some((_, SubjectAltName(names))))
                if matches!(
                    names.as_slice(),
                    [GeneralName::UniformResourceIdentifier(one)] if one.as_str() == self.signer
                )
        )
    }
}
