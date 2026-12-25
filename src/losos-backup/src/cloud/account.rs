//! Signing in to LosOS cloud for an app password, and revoking it.

use serde_json::Value;

use super::basic;
use crate::{config::Account, Error};

/// Trades the person's password for an app password of its own. Returns it
/// with the account under its user ID, the only name a box takes it with.
///
/// # Errors
/// When the box cannot be reached, or takes no such name and password.
pub fn sign_in(
    agent: &ureq::Agent,
    base: &str,
    login: &str,
    password: &str,
) -> Result<(String, Account), Error> {
    let ask = |path: &str| -> Result<Value, Error> {
        let reply = agent
            .get(&format!("{base}/ocs/v2.php/{path}"))
            .set("Authorization", &basic(login, password))
            .set("OCS-APIRequest", "true")
            .set("Accept", "application/json")
            .call();
        match reply {
            Err(ureq::Error::Status(401, _)) => Err(Error::new(
                "LosOS cloud did not accept that name and password.",
            )),
            reply => Ok(reply?.into_json()?),
        }
    };
    let user = ask("cloud/user")?
        .pointer("/ocs/data/id")
        .and_then(Value::as_str)
        .unwrap_or(login)
        .to_owned();
    // LosOS cloud lists it under the account's security settings, where it can
    // be revoked without changing the password.
    let app_password = ask("core/getapppassword")?
        .pointer("/ocs/data/apppassword")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::new("LosOS cloud gave no app password."))?
        .to_owned();
    let login = user.clone();
    Ok((app_password, Account { login, user }))
}

/// Revokes the app password being used.
///
/// # Errors
/// When the box cannot be reached or refuses the app password.
pub fn sign_out(
    agent: &ureq::Agent,
    base: &str,
    login: &str,
    app_password: &str,
) -> Result<(), Error> {
    agent
        .delete(&format!("{base}/ocs/v2.php/core/apppassword"))
        .set("Authorization", &basic(login, app_password))
        .set("OCS-APIRequest", "true")
        .call()?;
    Ok(())
}
