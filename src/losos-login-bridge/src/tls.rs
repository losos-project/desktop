//! The two ways to the box's LosOS Login.
//!
//! On the company network the box answers at `<host>.local` with a
//! certificate it made itself, which no authority signs. Joining fetches it
//! over plain HTTP and shows its fingerprint to compare with the box's own
//! pages, as losos-backup does when a person picks a box; from then on a
//! connection there must present exactly that certificate.
//!
//! Away from it, the box answers at its public name through its edge, with
//! a certificate a public authority signed: ureq's own roots check that one.

use std::{sync::Arc, time::Duration};

use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::CryptoProvider,
    pki_types::{CertificateDer, ServerName, UnixTime},
    DigitallySignedStruct, SignatureScheme,
};

use crate::Error;

mod certificate;

pub use certificate::{fetch_certificate, fingerprint, pem_to_der};

/// How long a login waits to reach the box before it tries the next way,
/// and then homed's own record: a login screen that hangs on a missing
/// network is worse than one that falls back.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
/// How long LosOS Login may take to answer once reached: an argon2id hash
/// on a small box takes a second or two.
pub const READ_TIMEOUT: Duration = Duration::from_secs(20);

fn builder() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(READ_TIMEOUT)
        .timeout_write(READ_TIMEOUT)
        // LosOS Login answers each call itself; a redirect would be the
        // http-to-https one, which never applies to these https URLs.
        .redirects(0)
        .user_agent(concat!("losos-login-bridge/", env!("CARGO_PKG_VERSION")))
}

/// An agent with ureq's own roots: for the box's public name, and for
/// plain HTTP, which only fetches the box's certificate.
#[must_use]
pub fn agent() -> ureq::Agent {
    builder().build()
}

/// An agent that accepts only `cert` (DER).
///
/// # Errors
/// When rustls refuses the protocol versions, which it does not with aws-lc.
pub fn pinned(cert: &[u8]) -> Result<ureq::Agent, Error> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| Error::new(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned {
            cert: cert.to_vec(),
            provider,
        }))
        .with_no_client_auth();
    Ok(builder().tls_config(Arc::new(config)).build())
}

/// Accepts the one certificate it holds, and checks the handshake's
/// signatures against it as any verifier would.
#[derive(Debug)]
struct Pinned {
    cert: Vec<u8>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if end_entity.as_ref() == self.cert.as_slice() {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
