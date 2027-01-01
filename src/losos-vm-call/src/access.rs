//! The calls the host's relay offers, and who may make each.

use std::path::Path;

/// Who may make a call through the host's relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Allow {
    /// Members of this group.
    Group(String),
    /// Anyone signed in at this computer right now, in the foreground: the
    /// person at the screen, which is who NetworkManager's own polkit rules
    /// let change the network.
    ActiveSession,
}

/// One call the host's relay offers, a line of its configuration:
/// `<name> <cid> <port> <allow>...`, where each allow is `group:<name>` or
/// `active-session`. Root may always call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub name: String,
    pub cid: u32,
    pub port: u32,
    pub allow: Vec<Allow>,
}

/// Reads the relay's configuration, skipping blank lines and `#` comments.
///
/// # Errors
/// Any other line that is not a call, so a typo does not quietly drop one.
pub fn parse_calls(text: &str) -> Result<Vec<Call>, String> {
    let mut calls = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("line {}: {what}: {line}", number + 1);
        let mut words = line.split_whitespace();
        let name = words.next().ok_or_else(|| bad("no name"))?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(bad("a name is letters, digits, - and _"));
        }
        let number_of = |word: Option<&str>, what: &str| {
            word.and_then(|w| w.parse::<u32>().ok())
                .ok_or_else(|| bad(what))
        };
        let cid = number_of(words.next(), "no vsock address")?;
        let port = number_of(words.next(), "no vsock port")?;
        let allow = words
            .map(|word| match word {
                "active-session" => Ok(Allow::ActiveSession),
                _ => word
                    .strip_prefix("group:")
                    .filter(|g| !g.is_empty())
                    .map(|g| Allow::Group(g.to_owned()))
                    .ok_or_else(|| bad("allow is group:<name> or active-session")),
            })
            .collect::<Result<_, _>>()?;
        calls.push(Call {
            name: name.to_owned(),
            cid,
            port,
            allow,
        });
    }
    Ok(calls)
}

/// Whether logind's record of a user, `/run/systemd/users/<uid>`, says they
/// have a session in the foreground.
#[must_use]
pub fn user_state_active(record: &str) -> bool {
    record.lines().any(|line| line.trim() == "STATE=active")
}

/// Whether the caller may make `call`: root, or a user one of its allows
/// covers. `groups` are the caller's group names, `logind` the directory of
/// logind's user records.
#[must_use]
pub fn allowed(call: &Call, uid: u32, groups: &[String], logind: &Path) -> bool {
    uid == 0
        || call.allow.iter().any(|allow| match allow {
            Allow::Group(group) => groups.iter().any(|g| g == group),
            Allow::ActiveSession => std::fs::read_to_string(logind.join(uid.to_string()))
                .is_ok_and(|record| user_state_active(&record)),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_calls() {
        let calls = parse_calls(
            "# the network machine\n\
             nmcli 4100 5000 group:networkmanager group:wheel active-session\n\
             \n\
             net-mode 4100 5001\n",
        )
        .unwrap();
        assert_eq!(
            calls,
            [
                Call {
                    name: "nmcli".into(),
                    cid: 4100,
                    port: 5000,
                    allow: vec![
                        Allow::Group("networkmanager".into()),
                        Allow::Group("wheel".into()),
                        Allow::ActiveSession,
                    ],
                },
                Call {
                    name: "net-mode".into(),
                    cid: 4100,
                    port: 5001,
                    allow: vec![],
                },
            ]
        );
        assert!(parse_calls("nmcli 4100").is_err());
        assert!(parse_calls("../x 4100 5000").is_err());
        assert!(parse_calls("nmcli 4100 5000 everyone").is_err());
    }

    #[test]
    fn who_may_call() {
        let dir = std::env::temp_dir().join(format!("losos-vm-call-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("1000"), "NAME=ana\nSTATE=active\n").unwrap();
        std::fs::write(dir.join("1001"), "NAME=bo\nSTATE=online\n").unwrap();
        let call = |allow| Call {
            name: "nmcli".into(),
            cid: 4100,
            port: 5000,
            allow,
        };
        let session = call(vec![Allow::ActiveSession]);
        assert!(allowed(&session, 1000, &[], &dir));
        assert!(!allowed(&session, 1001, &[], &dir));
        assert!(!allowed(&session, 1002, &[], &dir));
        assert!(allowed(&session, 0, &[], &dir));
        let wheel = call(vec![Allow::Group("wheel".into())]);
        assert!(allowed(
            &wheel,
            1001,
            &["users".into(), "wheel".into()],
            &dir
        ));
        assert!(!allowed(&wheel, 1000, &["users".into()], &dir));
        assert!(!allowed(&call(vec![]), 1000, &["wheel".into()], &dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
