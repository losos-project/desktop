//! A network share: how a person writes its address, how it is kept, and
//! what `mount` is told of it.

use crate::valid_name;

/// A network share a person added, kept on the machine's state disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub name: String,
    /// The kernel's filesystem (cifs, nfs) or davfs for WebDAV.
    pub fstype: String,
    /// What `mount` is given: `//server/share`, `server:/export`, or an
    /// http(s) URL.
    pub source: String,
    pub user: String,
    pub password: String,
}

/// A share's URL as a person writes it, `smb://server/share/folder`,
/// `nfs://server/export` or `davs://server/remote.php/dav/files/me` (or
/// https://), as the filesystem and source `mount` takes.
#[must_use]
pub fn parse_url(url: &str) -> Option<(&'static str, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if host.is_empty() || host.contains(['@', ' ', ',']) || path.contains(',') {
        return None;
    }
    match scheme {
        "smb" | "cifs" if !path.is_empty() => Some(("cifs", format!("//{host}/{path}"))),
        "nfs" => Some(("nfs", format!("{host}:/{path}"))),
        "dav" | "http" => Some(("davfs", format!("http://{host}/{path}"))),
        "davs" | "https" => Some(("davfs", format!("https://{host}/{path}"))),
        _ => None,
    }
}

impl Share {
    #[must_use]
    pub fn to_text(&self) -> String {
        format!(
            "name={}\nfstype={}\nsource={}\nuser={}\npassword={}\n",
            self.name, self.fstype, self.source, self.user, self.password
        )
    }

    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let get = |key: &str| {
            text.lines().find_map(|line| {
                let (k, v) = line.split_once('=')?;
                (k == key).then(|| v.to_owned())
            })
        };
        Some(Self {
            name: get("name").filter(|n| valid_name(n))?,
            fstype: get("fstype")?,
            source: get("source")?,
            user: get("user").unwrap_or_default(),
            password: get("password").unwrap_or_default(),
        })
    }

    /// The `-o` options for mounting it: nothing on it runs, and a server
    /// that goes away makes calls fail rather than hang.
    pub fn options(&self) -> String {
        let mut options = vec!["nosuid".to_owned(), "nodev".to_owned(), "noexec".to_owned()];
        match self.fstype.as_str() {
            "cifs" => {
                if self.user.is_empty() {
                    options.push("guest".into());
                } else {
                    options.push(format!("username={}", self.user));
                    // The kernel's own escape for a comma in an option.
                    options.push(format!("password={}", self.password.replace(',', ",,")));
                }
                options.push("soft".into());
            }
            "nfs" => {
                options.extend(["soft", "timeo=100", "nolock"].map(str::to_owned));
            }
            _ => {}
        }
        options.join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_share_urls() {
        assert_eq!(
            parse_url("smb://nas/photos/2026"),
            Some(("cifs", "//nas/photos/2026".into()))
        );
        assert_eq!(
            parse_url("nfs://nas/export"),
            Some(("nfs", "nas:/export".into()))
        );
        assert_eq!(
            parse_url("davs://box.local/remote.php/dav/files/me"),
            Some(("davfs", "https://box.local/remote.php/dav/files/me".into()))
        );
        assert_eq!(parse_url("smb://nas"), None);
        assert_eq!(parse_url("smb://a,b/x"), None);
        assert_eq!(parse_url("ftp://nas/x"), None);
    }

    #[test]
    fn keeps_shares() {
        let share = Share {
            name: "Photos".into(),
            fstype: "cifs".into(),
            source: "//nas/photos".into(),
            user: "me".into(),
            password: "pw".into(),
        };
        assert_eq!(Share::from_text(&share.to_text()), Some(share.clone()));
        assert!(share.options().contains("username=me"));
        let guest = Share {
            user: String::new(),
            ..share
        };
        assert!(guest.options().contains("guest"));
    }
}
