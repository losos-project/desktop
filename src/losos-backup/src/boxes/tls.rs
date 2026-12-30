//! The connections to a box: each goes to its route's address, and over TLS
//! accepts only the box's pinned certificate.

use std::{io, net::SocketAddr, sync::Arc, time::Duration};

use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::CryptoProvider,
    pki_types::{CertificateDer, ServerName, UnixTime},
    DigitallySignedStruct, SignatureScheme,
};
use tracing::debug;

use super::{fingerprint, Route};
use crate::Error;

/// An agent whose every connection goes to `route`'s address, whatever
/// name the URL has, so the name is still what `Host` and TLS carry.
fn builder(route: &Route) -> ureq::AgentBuilder {
    let address = route.address;
    ureq::AgentBuilder::new()
        .resolver(move |netloc: &str| -> io::Result<Vec<SocketAddr>> {
            let port = netloc
                .rsplit_once(':')
                .and_then(|(_, p)| p.parse().ok())
                .unwrap_or(443);
            Ok(vec![SocketAddr::new(address, port)])
        })
        .timeout_connect(Duration::from_secs(15))
        // A chunk of a large file, or Nextcloud assembling one, can take a
        // while on a small box.
        .timeout_read(Duration::from_mins(5))
        .timeout_write(Duration::from_mins(5))
        .redirects(0)
        .user_agent(concat!("losos-backup/", env!("CARGO_PKG_VERSION")))
}

/// An agent for plain HTTP, which only fetches the box's certificate.
#[must_use]
pub fn plain(route: &Route) -> ureq::Agent {
    builder(route).build()
}

/// An agent that talks to the box over TLS, accepting only `cert`.
///
/// # Errors
/// When rustls refuses the protocol versions, which it does not with aws-lc.
pub fn pinned(route: &Route, cert: &[u8]) -> Result<ureq::Agent, Error> {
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
    Ok(builder(route).tls_config(Arc::new(config)).build())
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
            debug!(
                presented = fingerprint(end_entity.as_ref()),
                "not the box's certificate"
            );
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
