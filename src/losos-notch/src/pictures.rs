//! The preview pictures of one laptop, downloaded and measured.

use std::{thread, time::Duration};

use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig},
};

use crate::{answer::Answer, error::Error, laptop::Laptop, notch::Seen, picture::Picture};

pub struct Pictures {
    addresses: Vec<String>,
    agent: Agent,
}

impl Pictures {
    /// Up to eighty: more do not change what most of them show.
    pub fn of(laptop: &Laptop, answer: Answer) -> Self {
        let mut addresses = answer.of(laptop);
        addresses.truncate(80);
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier);
        let config = Agent::config_builder()
            .https_only(true)
            .timeout_global(Some(Duration::from_secs(15)))
            // Nothing that tells this system from others.
            .user_agent("Mozilla/5.0")
            .tls_config(tls.build());
        Self {
            addresses,
            agent: config.build().into(),
        }
    }

    /// What each picture shows, eight of them at a time. None of them
    /// arriving is the network's fault, not an answer.
    pub fn measured(&self) -> Result<Vec<Seen>, Error> {
        let share = self.addresses.len().div_ceil(8).max(1);
        let seen: Vec<Seen> = thread::scope(|scope| {
            let parts = self.addresses.chunks(share);
            let parts: Vec<_> = parts.map(|part| scope.spawn(|| self.part(part))).collect();
            let done = parts.into_iter().filter_map(|part| part.join().ok());
            done.flatten().collect()
        });
        if seen.is_empty() && !self.addresses.is_empty() {
            return Err(Error::NoPictures);
        }
        Ok(seen)
    }

    /// The pictures of these addresses that could be downloaded.
    fn part(&self, addresses: &[String]) -> Vec<Seen> {
        let files = addresses.iter().filter_map(|address| self.file(address));
        files
            .map(|file| Picture::read(&file).map_or(Seen::Unsure, |picture| Seen::on(&picture)))
            .collect()
    }

    fn file(&self, address: &str) -> Option<Vec<u8>> {
        let body = self.agent.get(address).call().ok()?.into_body();
        body.into_with_config().limit(2 << 20).read_to_vec().ok()
    }
}
