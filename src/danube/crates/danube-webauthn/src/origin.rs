//! Which page may ask in which site's name: origins, relying party IDs and
//! the public suffixes no site may claim.

/// The origin of `uri`, `https://host[:port]`, if a page there may use
/// WebAuthn: https, or http on the machine itself, as the specification's
/// "potentially trustworthy" origins go.
pub fn origin_of(uri: &str) -> Option<(String, String)> {
    let (scheme, rest) = uri.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    // No user:password@ in front of the host.
    let authority = authority.rsplit('@').next()?;
    let host = match authority.strip_prefix('[') {
        // An IPv6 literal: never a valid RP ID, and no use to anyone here.
        Some(_) => return None,
        None => authority.split(':').next()?,
    }
    .to_ascii_lowercase();
    let trustworthy = match scheme {
        "https" => true,
        "http" => host == "localhost" || host.ends_with(".localhost"),
        _ => false,
    };
    if !trustworthy || host.is_empty() {
        return None;
    }
    Some((
        format!("{scheme}://{}", authority.to_ascii_lowercase()),
        host,
    ))
}

/// Whether a page on `host` may use `rp_id`: the host itself or a domain it
/// is under, as long as that is not a public suffix such as `co.uk`, which
/// would let every site under it share credentials.
pub fn rp_id_allowed(rp_id: &str, host: &str) -> bool {
    let rp_id = rp_id.to_ascii_lowercase();
    if rp_id.is_empty() || rp_id.parse::<std::net::IpAddr>().is_ok() {
        return false;
    }
    let under = host == rp_id || host.ends_with(&format!(".{rp_id}"));
    if !under {
        return false;
    }
    if rp_id == "localhost" || rp_id.ends_with(".localhost") {
        return true;
    }
    // psl names the public suffix a domain ends in; a domain that is its
    // own suffix is one nobody registers.
    match psl::suffix(rp_id.as_bytes()) {
        Some(suffix) => suffix.as_bytes() != rp_id.as_bytes(),
        None => false,
    }
}

/// Whether two hosts are under the same registrable domain.
pub(super) fn same_site(a: &str, b: &str) -> bool {
    match (psl::domain(a.as_bytes()), psl::domain(b.as_bytes())) {
        (Some(a), Some(b)) => a.as_bytes() == b.as_bytes(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        assert_eq!(
            origin_of("https://account.proton.me/login?x=1"),
            Some((
                "https://account.proton.me".into(),
                "account.proton.me".into()
            ))
        );
        assert_eq!(
            origin_of("https://User@Example.com:8443/"),
            Some(("https://example.com:8443".into(), "example.com".into()))
        );
        assert_eq!(
            origin_of("http://localhost:8080/"),
            Some(("http://localhost:8080".into(), "localhost".into()))
        );
        assert_eq!(origin_of("http://example.com/"), None);
        assert_eq!(origin_of("file:///home/user/x.html"), None);
        assert_eq!(origin_of("https://[::1]/"), None);
    }

    #[test]
    fn rp_ids() {
        assert!(rp_id_allowed("proton.me", "account.proton.me"));
        assert!(rp_id_allowed("account.proton.me", "account.proton.me"));
        assert!(rp_id_allowed("slovensko.sk", "www.slovensko.sk"));
        // Another site, or a suffix everyone shares.
        assert!(!rp_id_allowed("google.com", "account.proton.me"));
        assert!(!rp_id_allowed("me", "account.proton.me"));
        assert!(!rp_id_allowed("co.uk", "bank.co.uk"));
        assert!(!rp_id_allowed("github.io", "someone.github.io"));
        assert!(!rp_id_allowed("ton.me", "account.proton.me"));
        assert!(rp_id_allowed("localhost", "localhost"));
        assert!(!rp_id_allowed("127.0.0.1", "127.0.0.1"));
    }
}
