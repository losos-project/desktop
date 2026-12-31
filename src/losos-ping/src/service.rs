//! The service that signs tokens and counts pings.

use std::time::Duration;

use miette::{IntoDiagnostic, Result};
use ureq::Agent;

/// What is asked of the service. The tests have one of their own.
pub trait Service {
    /// The blind signatures of a batch's numbers.
    ///
    /// # Errors
    /// When the service cannot be reached or refuses.
    fn sign(&self, blinded: &[u8]) -> Result<Vec<u8>>;

    /// Send `PING` with a token, and return the answer.
    ///
    /// # Errors
    /// When the service cannot be reached or refuses.
    fn ping(&self, token: &str) -> Result<Vec<u8>>;
}

/// The service at an address, over HTTPS alone.
pub struct Https {
    agent: Agent,
    address: String,
}

impl Https {
    /// The service whose pings go to `address`.
    #[must_use]
    pub fn new(address: &str) -> Self {
        // Only a service on this computer is asked without TLS.
        let here = address.starts_with("http://127.0.0.1:");
        let config = Agent::config_builder()
            .https_only(!here)
            // Every LosOS Desktop says this and no version.
            .user_agent("LosOS Desktop")
            // A service that slept answers after about a minute.
            .timeout_global(Some(Duration::from_secs(150)))
            .build();
        Self {
            agent: config.into(),
            address: address.to_owned(),
        }
    }
}

impl Service for Https {
    fn sign(&self, blinded: &[u8]) -> Result<Vec<u8>> {
        let request = self.agent.post(format!("{}/tokens", self.address));
        let mut answer = request
            .content_type("application/octet-stream")
            .send(blinded)
            .into_diagnostic()?;
        answer.body_mut().read_to_vec().into_diagnostic()
    }

    fn ping(&self, token: &str) -> Result<Vec<u8>> {
        let request = self.agent.post(&self.address);
        let mut answer = request
            .header("authorization", format!("Bearer {token}"))
            .content_type("text/plain")
            .send("PING")
            .into_diagnostic()?;
        answer.body_mut().read_to_vec().into_diagnostic()
    }
}
