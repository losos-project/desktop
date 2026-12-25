//! What userdb and homed know about a name.

use std::process::Stdio;

use serde_json::Value;

use super::homectl::tool;
use crate::join::Joined;

/// The userdb service that hands out homed's records.
const HOMED_SERVICE: &str = "io.systemd.Home";

/// What userdb knows about a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known {
    /// Nobody by that name.
    Nobody,
    /// A homed record.
    Home(Record),
    /// Someone else: a system account, or one from /etc/passwd.
    Other,
}

/// The parts of a homed record the bridge reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub realm: Option<String>,
    pub real_name: Option<String>,
    pub email: Option<String>,
    pub member_of: Vec<String>,
    pub locked: bool,
}

impl Record {
    /// One record from `userdbctl --service=io.systemd.Home user ...
    /// --json=short`. Which service answered is not in the record itself,
    /// so the query names homed's.
    pub fn parse(json: &str) -> Option<Record> {
        let v = serde_json::from_str::<Value>(json.trim().trim_start_matches('\u{1e}')).ok()?;
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        Some(Record {
            realm: text("realm"),
            real_name: text("realName"),
            email: text("emailAddress"),
            member_of: v
                .get("memberOf")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|g| g.as_str().map(str::to_owned))
                .collect(),
            locked: v.get("locked").and_then(Value::as_bool) == Some(true),
        })
    }
}

impl Record {
    /// Whether this is a company account of `joined`'s.
    #[must_use]
    pub fn is_company(&self, joined: &Joined) -> bool {
        self.realm.as_deref() == Some(joined.realm.as_str())
    }
}

/// `userdbctl user ARGS --json=short`, asking homed alone when `homed`:
/// what it printed, if it found anyone.
pub(crate) fn userdb(homed: bool, args: &[&str]) -> Option<String> {
    let mut command = tool("userdbctl");
    if homed {
        command.arg(format!("--service={HOMED_SERVICE}"));
    }
    let output = command
        .arg("user")
        .args(args)
        .arg("--json=short")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Looks `user` up in userdb: homed first, then every other service.
pub fn lookup(user: &str) -> Known {
    if let Some(json) = userdb(true, &[user]) {
        return Record::parse(&json).map_or(Known::Nobody, Known::Home);
    }
    if userdb(false, &[user]).is_some() {
        return Known::Other;
    }
    Known::Nobody
}
