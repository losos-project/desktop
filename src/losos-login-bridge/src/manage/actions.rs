//! The steps a job may take, and reading them from what the box sent.

use serde_json::{Map, Value};

/// The steps a job may take, and the `with:` each one needs: the same list
/// as the box's `DESKTOP_ACTIONS`.
pub const ACTIONS: &[(&str, &[&str])] = &[
    ("losos/desktop-status", &[]),
    ("losos/desktop-update", &[]),
    ("losos/desktop-reboot", &[]),
    ("losos/desktop-channel", &["channel"]),
    ("losos/desktop-lock", &["user"]),
    ("losos/desktop-unlock", &["user"]),
];

/// One step, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Status,
    Update,
    Reboot,
    Channel(String),
    Lock(String),
    Unlock(String),
}

/// A `with:` value: a channel or an account name.
fn plain(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A step as the box sent it: `{"uses", "with", "name"}`.
///
/// # Errors
/// When it is not one of [`ACTIONS`], or its `with:` is not the one it needs.
pub fn parse_step(step: &Value) -> Result<(String, Action), String> {
    let uses = step.get("uses").and_then(Value::as_str).unwrap_or_default();
    let Some((action, takes)) = ACTIONS.iter().find(|(a, _)| *a == uses) else {
        return Err(format!("{uses:?} is not a step this computer takes"));
    };
    let with = match step.get("with") {
        None => Map::new(),
        Some(Value::Object(m)) => m.clone(),
        Some(_) => return Err(format!("{action}: with is not a mapping")),
    };
    let mut value = None;
    for (k, v) in &with {
        let v = v.as_str().unwrap_or_default();
        if !takes.contains(&k.as_str()) || !plain(v) {
            return Err(format!("{action}: with.{k} is not one this step takes"));
        }
        value = Some(v.to_owned());
    }
    let needs = |what: &str| value.clone().ok_or(format!("{action} needs with.{what}"));
    let parsed = match *action {
        "losos/desktop-status" => Action::Status,
        "losos/desktop-update" => Action::Update,
        "losos/desktop-reboot" => Action::Reboot,
        "losos/desktop-channel" => Action::Channel(needs("channel")?),
        "losos/desktop-lock" => Action::Lock(needs("user")?),
        _ => Action::Unlock(needs("user")?),
    };
    let name = step
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or(action);
    Ok((name.to_owned(), parsed))
}

/// A job's steps, every one checked before any runs.
///
/// # Errors
/// When there are no steps, or one of them is not allowed.
pub fn parse_job(payload: &Value) -> Result<Vec<(String, Action)>, String> {
    let steps = payload
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("the job has no steps")?;
    if steps.is_empty() {
        return Err("the job has no steps".into());
    }
    steps.iter().map(parse_step).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn takes_only_the_fixed_steps() {
        let job = json!({ "steps": [
            { "uses": "losos/desktop-update", "with": {}, "name": "Update" },
            { "uses": "losos/desktop-lock", "with": { "user": "bob" } },
            { "uses": "losos/desktop-channel", "with": { "channel": "weekly" } },
        ]});
        assert_eq!(
            parse_job(&job).unwrap(),
            vec![
                ("Update".into(), Action::Update),
                ("losos/desktop-lock".into(), Action::Lock("bob".into())),
                (
                    "losos/desktop-channel".into(),
                    Action::Channel("weekly".into())
                ),
            ]
        );
        for bad in [
            json!({ "steps": [] }),
            json!({ "steps": [{ "run": "rm -rf /" }] }),
            json!({ "steps": [{ "uses": "actions/checkout@v4" }] }),
            json!({ "steps": [{ "uses": "losos/desktop-lock" }] }),
            json!({ "steps": [{ "uses": "losos/desktop-lock", "with": { "user": "a b" } }] }),
            json!({ "steps": [{ "uses": "losos/desktop-update", "with": { "x": "y" } }] }),
            json!({ "steps": [{ "uses": "losos/desktop-channel", "with": { "channel": "../x" } }] }),
        ] {
            assert!(parse_job(&bad).is_err(), "{bad}");
        }
        // One bad step and none run.
        let mixed = json!({ "steps": [
            { "uses": "losos/desktop-status" },
            { "uses": "losos/desktop-shell" },
        ]});
        assert!(parse_job(&mixed).is_err());
    }
}
