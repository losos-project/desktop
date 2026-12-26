//! Fetching the lists, keeping the last good copy of each.

use std::fs;
use std::io::Read;
use std::time::Duration;

use tracing::{info, warn};
use ureq::tls::{RootCerts, TlsConfig};

use super::{compile, entries, slug, write_atomic, Paths};
use crate::own::Own;
use crate::Error;

/// A list is never trusted to be larger than this; EasyList is about 2 MB.
const MAX_LIST_BYTES: u64 = 64 << 20;

/// Fetches every list, keeping the last good copy of one that fails, then
/// compiles. Returns how many lists could not be fetched; compiling goes
/// ahead with what there is, so one list host being down blocks no less
/// than yesterday.
pub fn update(paths: &Paths) -> Result<usize, Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_mins(1)))
        .user_agent("losos-adblock")
        // The system's certificates, not the ones ureq brings.
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut failed = 0;
    for source in entries(paths, "lists", Own::List) {
        if let Err(error) = fetch(&agent, paths, &source) {
            warn!(%source, %error, "keeping the last copy of this list");
            failed += 1;
        }
    }
    compile(paths)?;
    Ok(failed)
}

/// Downloads one list, sending the `ETag` of the copy we have so an unchanged
/// list costs one round trip.
fn fetch(agent: &ureq::Agent, paths: &Paths, source: &str) -> Result<(), Error> {
    if source.starts_with('/') {
        // A local file is read where it is when compiling.
        return Ok(());
    }
    // A list decides what the whole system blocks, and over plain HTTP
    // anyone on the way could write it.
    if !source.starts_with("https://") {
        return Err(Error::Source(source.to_owned()));
    }
    let base = paths.downloads().join(slug(source));
    let body_path = base.with_extension("txt");
    let etag_path = base.with_extension("etag");
    let mut request = agent.get(source);
    if body_path.exists() {
        if let Ok(etag) = fs::read_to_string(&etag_path) {
            request = request.header("If-None-Match", etag.trim());
        }
    }
    let response = request
        .call()
        .map_err(|e| Error::Fetch(source.to_owned(), e.to_string()))?;
    if response.status() == 304 {
        info!(%source, "unchanged");
        return Ok(());
    }
    let etag = response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_LIST_BYTES)
        .read_to_end(&mut body)
        .map_err(|e| Error::Fetch(source.to_owned(), e.to_string()))?;
    let text = String::from_utf8_lossy(&body);
    // A captive portal or an error page answers 200 with HTML; that is not
    // a list, and replacing a good copy with it would unblock everything.
    if text.trim_start().starts_with('<') {
        return Err(Error::Fetch(
            source.to_owned(),
            "the response is HTML, not a filter list".into(),
        ));
    }
    write_atomic(&body_path, text.as_bytes()).map_err(|e| Error::Write(body_path.clone(), e))?;
    match etag {
        Some(etag) => write_atomic(&etag_path, etag.as_bytes()),
        None => fs::remove_file(&etag_path).or(Ok(())),
    }
    .map_err(|e| Error::Write(etag_path, e))?;
    info!(%source, bytes = body.len(), "fetched");
    Ok(())
}
