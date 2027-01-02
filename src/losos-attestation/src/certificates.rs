//! The pinned root, and the certificates that may lie between it and a
//! signature.
use alloc::vec::Vec;

use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, SignatureVerificationAlgorithm, UnixTime};
use webpki::ring::{ECDSA_P256_SHA256, ECDSA_P256_SHA384, ECDSA_P384_SHA256, ECDSA_P384_SHA384};
use webpki::{EndEntityCert, anchor_from_trusted_cert};

use crate::purpose::Purpose;
use crate::refusal::Refusal;

#[derive(Debug, Clone)]
pub(crate) struct Certificates {
    roots: Vec<CertificateDer<'static>>,
    others: Vec<CertificateDer<'static>>,
}

impl Certificates {
    pub(crate) fn new(roots: &str) -> Result<Self, Refusal> {
        let roots = Self::read(roots)?;
        if roots.is_empty() {
            return Err(Refusal::Unreadable("root certificate"));
        }
        Ok(Self {
            roots,
            others: Vec::new(),
        })
    }

    /// With more certificates that may lie in between, in PEM.
    pub(crate) fn with(&self, others: &str) -> Result<Self, Refusal> {
        let mut with = self.clone();
        with.others.extend(Self::read(others)?);
        Ok(with)
    }

    pub(crate) fn others(&self) -> &[CertificateDer<'static>] {
        &self.others
    }

    /// Whether `certificate` was good for `purpose` at `time`, by a chain
    /// that ends at a root, and made `signature` over `message`.
    pub(crate) fn signed(
        &self,
        certificate: &CertificateDer<'_>,
        purpose: Purpose,
        time: UnixTime,
        message: &[u8],
        signature: &[u8],
    ) -> bool {
        let anchors: Vec<_> = self
            .roots
            .iter()
            .filter_map(|root| anchor_from_trusted_cert(root).ok())
            .collect();
        if !purpose.is_of(certificate) {
            return false;
        }
        EndEntityCert::try_from(certificate).is_ok_and(|signer| {
            let algorithms = Self::algorithms();
            signer
                .verify_for_usage(
                    &algorithms,
                    &anchors,
                    &self.others,
                    time,
                    purpose.usage(),
                    None,
                    None,
                )
                .is_ok()
                && algorithms.iter().any(|algorithm| {
                    signer
                        .verify_signature(*algorithm, message, signature)
                        .is_ok()
                })
        })
    }

    fn read(pem: &str) -> Result<Vec<CertificateDer<'static>>, Refusal> {
        CertificateDer::pem_slice_iter(pem.as_bytes())
            .collect::<Result<_, _>>()
            .map_err(|_| Refusal::Unreadable("certificate"))
    }

    /// What GitHub's certificates and signatures use, on either curve.
    fn algorithms() -> [&'static dyn SignatureVerificationAlgorithm; 4] {
        [
            ECDSA_P256_SHA256,
            ECDSA_P256_SHA384,
            ECDSA_P384_SHA256,
            ECDSA_P384_SHA384,
        ]
    }
}
