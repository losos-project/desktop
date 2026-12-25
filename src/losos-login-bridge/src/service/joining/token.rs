//! The token the box gives this computer for its people list.

use std::{io::Write, path::Path};

use serde_json::{json, Value};

use crate::{login::Session, service::Joining, Error};

/// The token this computer reads the people list with between logins
/// ([`crate::sync`]), or `None` from an older box, which has none to give.
pub(super) fn directory_token(session: &Session, host: &str) -> Result<Option<String>, Joining> {
    let answer = session
        .post_json(
            "/api/devices/directory",
            &json!({ "device": device_name() }),
        )
        .map_err(|e| {
            Joining::failed(format!(
                "{host} did not join this computer to its people list: {e}"
            ))
        })?;
    let Some(answer) = answer else {
        return Ok(None);
    };
    match answer.get("token").and_then(Value::as_str) {
        Some(token) => Ok(Some(token.to_owned())),
        None => Err(Joining::failed(format!(
            "{host} gave this computer no token"
        ))),
    }
}

/// Writes `token` to `path`, or removes an earlier join's when there is none.
pub(super) fn keep_token(path: &Path, token: Option<&str>) -> Result<(), Error> {
    match token {
        Some(token) => write_secret(path, token),
        None => match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        },
    }
}

/// This computer's name as the box lists it: the host name, with anything
/// the box does not take in a device name (`validate_device`) left out.
fn device_name() -> String {
    let name: String = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_'))
        .take(48)
        .collect();
    if name.is_empty() {
        "losos-desktop".to_owned()
    } else {
        name
    }
}

/// Writes `secret` to `path`, 0600 from the start, and renames it in.
fn write_secret(path: &Path, secret: &str) -> Result<(), Error> {
    use std::os::unix::fs::OpenOptionsExt;
    let partial = path.with_extension("partial");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&partial)?;
    file.write_all(secret.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&partial, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn keeps_the_token_to_root_and_drops_an_earlier_one() {
        let path = std::env::temp_dir().join(format!("losos-token-{}", std::process::id()));
        assert_eq!(keep_token(&path, None), Ok(()));
        keep_token(&path, Some("secret")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "secret");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        keep_token(&path, None).unwrap();
        assert!(!path.exists());
    }
}
