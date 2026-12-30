//! Every connection this program makes: HTTPS only, limited in size, and
//! through Tor or not at all when the person chose Tor.

use std::{fs::File, io::Read, io::Write, path::Path, time::Duration};

use sha2::{Digest as _, Sha256};
use ureq::{
    Agent, Body, Proxy,
    http::Response,
    tls::{RootCerts, TlsConfig},
};

use crate::{digest::Digest, error::Error, route::Route};

pub struct Client {
    agent: Agent,
    route: Route,
}

/// What came back for a list that may not have changed.
pub enum Changed {
    No,
    Yes { body: Vec<u8>, etag: Option<String> },
}

impl Client {
    pub fn new(route: Route) -> Result<Self, Error> {
        // Never skipped: without it, the person would connect directly.
        let tor = route.proxy().map(Proxy::new).transpose();
        let tor = tor.map_err(|e| Error::Unreachable("Tor".into(), e.to_string()))?;
        let config = Agent::config_builder()
            .https_only(true)
            // Tor answers once it has built a way through, which takes longer.
            .timeout_connect(Some(Duration::from_secs(if tor.is_some() {
                120
            } else {
                30
            })))
            .timeout_recv_response(Some(Duration::from_mins(1)))
            .user_agent("losos-catalogues")
            // The system's certificates, not ones ureq brings.
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .http_status_as_error(false);
        let config = match route {
            Route::Tor => config.proxy(tor),
            // ureq's own choice, which is HTTPS_PROXY where one is set.
            Route::Direct | Route::Schizo => config,
        };
        Ok(Self {
            agent: config.build().into(),
            route,
        })
    }

    pub fn get(&self, url: &str, megabytes: u64) -> Result<Vec<u8>, Error> {
        self.get_with(url, &[], megabytes)
    }

    pub fn get_with(
        &self,
        url: &str,
        headers: &[(&str, String)],
        megabytes: u64,
    ) -> Result<Vec<u8>, Error> {
        let mut request = self.agent.get(url);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        Self::body(url, self.answer(url, request.call())?, megabytes)
    }

    pub fn post(
        &self,
        url: &str,
        headers: &[(&str, String)],
        body: &[u8],
        megabytes: u64,
    ) -> Result<Vec<u8>, Error> {
        let mut request = self.agent.post(url);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        Self::body(url, self.answer(url, request.send(body))?, megabytes)
    }

    /// Asks for a list only if it is not the one `etag` names.
    pub fn changed(&self, url: &str, etag: &str, megabytes: u64) -> Result<Changed, Error> {
        let mut request = self.agent.get(url);
        if !etag.is_empty() {
            request = request.header("If-None-Match", etag);
        }
        let response = self.answer(url, request.call())?;
        if response.status() == 304 {
            return Ok(Changed::No);
        }
        let etag = response
            .headers()
            .get("etag")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let body = Self::body(url, response, megabytes)?;
        Ok(Changed::Yes { body, etag })
    }

    /// Saves a file, saying how far it is, and gives back its digest.
    pub fn save(
        &self,
        url: &str,
        to: &Path,
        mut progress: impl FnMut(u64, Option<u64>),
    ) -> Result<Digest, Error> {
        let response = self.answer(url, self.agent.get(url).call())?;
        let size = response.body().content_length();
        let mut from = response.into_body().into_reader();
        let failed = |error| Error::File(to.to_owned(), error);
        let mut file = File::create(to).map_err(failed)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 1 << 16];
        let mut done = 0;
        loop {
            let read = from
                .read(&mut buffer)
                .map_err(|e| Error::Unreachable(Self::host(url), e.to_string()))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read]).map_err(failed)?;
            done += read as u64;
            progress(done, size);
        }
        // A server that says how much it sends and stops before that.
        if size.is_some_and(|size| size != done) {
            let why = "the download stopped before its end".to_owned();
            return Err(Error::Unreachable(Self::host(url), why));
        }
        Ok(Digest::finished(hasher))
    }

    /// The answer, unless it is a refusal.
    fn answer(
        &self,
        url: &str,
        answer: Result<Response<Body>, ureq::Error>,
    ) -> Result<Response<Body>, Error> {
        let response = match answer {
            Ok(response) => response,
            Err(ureq::Error::RequireHttpsOnly(_)) => {
                return Err(Error::NotSecure(Self::host(url)));
            }
            Err(error) => return Err(Error::Unreachable(Self::host(url), error.to_string())),
        };
        let status = response.status();
        if status.is_success() || status == 304 {
            Ok(response)
        } else if self.route.is_tor() {
            Err(Error::RefusedTor(Self::host(url), status.as_u16()))
        } else {
            Err(Error::Refused(Self::host(url), status.as_u16()))
        }
    }

    fn body(url: &str, response: Response<Body>, megabytes: u64) -> Result<Vec<u8>, Error> {
        let mut body = Vec::new();
        let limit = megabytes << 20;
        response
            .into_body()
            .into_reader()
            .take(limit + 1)
            .read_to_end(&mut body)
            .map_err(|e| Error::Unreachable(Self::host(url), e.to_string()))?;
        if body.len() as u64 > limit {
            return Err(Error::TooLarge(Self::host(url), megabytes));
        }
        Ok(body)
    }

    /// The server's name, for a message without the search or the token.
    fn host(url: &str) -> String {
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        rest.split(['/', '?']).next().unwrap_or(rest).to_owned()
    }
}
