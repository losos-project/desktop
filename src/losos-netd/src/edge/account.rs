//! The account the person set on the edge, read from the host's share.

/// What the person set: the file `edge` in the host's share, `key value`
/// lines. The id and token are the account on the edge (a tenant marked
/// `exit`); the URL is the edge to use when no gateway is in reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub token: String,
    pub url: Option<String>,
}

impl Account {
    /// Reads the file's text.
    ///
    /// # Errors
    /// When a line is not understood, the id or the token is missing, or the
    /// URL is not a plain http(s) one.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (mut id, mut token, mut url) = (None, None, None);
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match line.split_once(char::is_whitespace) {
                Some(("id", v)) => id = Some(v.trim().to_owned()),
                Some(("token", v)) => token = Some(v.trim().to_owned()),
                Some(("url", v)) => url = Some(v.trim().trim_end_matches('/').to_owned()),
                _ => {
                    return Err(format!(
                        "not understood: {}",
                        line.split(' ').next().unwrap_or("")
                    ))
                }
            }
        }
        let id = id.filter(|s| !s.is_empty()).ok_or("no id")?;
        let token = token.filter(|s| !s.is_empty()).ok_or("no token")?;
        if let Some(u) = &url {
            if !losos_edge_path::plain_http_url(u) {
                return Err(format!("not an http(s) URL: {u}"));
            }
        }
        Ok(Account { id, token, url })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_account() {
        let a = Account::parse("id alice\ntoken s3cret\nurl https://edge.example/\n").unwrap();
        assert_eq!(a.id, "alice");
        assert_eq!(a.url.as_deref(), Some("https://edge.example"));
        assert!(Account::parse("id alice\n").is_err());
        assert!(Account::parse("id a\ntoken t\nurl ftp://x\n").is_err());
        assert!(Account::parse("id a\ntoken t\nmode x\n").is_err());
    }
}
