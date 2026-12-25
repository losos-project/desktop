//! A box: its host, its port and the release it runs.

/// A box, as the entry for it shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LososBox {
    /// Its `.local` name, `mattbox.local`.
    pub host: String,
    /// Its front port, 80 on every box so far.
    pub port: u16,
    /// The release its announcement names, when it announces one.
    pub version: Option<String>,
}

impl LososBox {
    /// A box at `host`, if `host` is a host name. Anything on the LAN can
    /// answer mDNS, and the name ends up on an `Exec` line, so only the
    /// characters a DNS name has get that far.
    #[must_use]
    pub fn new(host: &str, port: u16, version: Option<&str>) -> Option<LososBox> {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        let valid = !host.is_empty()
            // The name goes into file names with a prefix and a suffix of
            // their own: short enough that none of them is too long.
            && host.len() <= 160
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            });
        valid.then(|| LososBox {
            host,
            port,
            version: version
                .filter(|v| {
                    !v.is_empty() && v.len() <= 64 && v.chars().all(|c| c.is_ascii_graphic())
                })
                .map(str::to_owned),
        })
    }

    /// The address of its admin pages, and of the box for `losos`, which
    /// pins whatever certificate the box serves there. By name rather than
    /// by address, as the handbook's links are, so it survives a new lease.
    #[must_use]
    pub fn url(&self) -> String {
        match self.port {
            80 => format!("http://{}", self.host),
            port => format!("http://{}:{port}", self.host),
        }
    }

    /// What the box calls itself: the name without `.local`.
    #[must_use]
    pub fn name(&self) -> &str {
        self.host
            .strip_suffix(".local")
            .filter(|n| !n.is_empty())
            .unwrap_or(&self.host)
    }

    /// The box at `url`, the address `losos hosts` lists for it, when its
    /// host is a host name.
    #[must_use]
    pub fn at(url: &str) -> Option<LososBox> {
        let rest = url
            .strip_prefix("http://")
            .or_else(|| url.strip_prefix("https://"))?;
        let authority = rest.split('/').next()?;
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok()?),
            None => (authority, 80),
        };
        LososBox::new(host, port, None)
    }
}
