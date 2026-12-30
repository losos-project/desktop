//! Signing in to the box's accounts, and out of them.

use std::io::{self, IsTerminal, Read, Write};

use losos_backup::{
    cloud,
    config::{Account, Paths},
    forge, host_name, login,
};
use miette::{miette, IntoDiagnostic, Result};

use super::agent;
use crate::report;

/// Both accounts at once, through LosOS Login (`login`): the link and the
/// code go to standard output as one JSON line for Settings to show, then
/// this waits for the person to approve them in a browser, and prints
/// which accounts it signed in to.
pub fn sign_in_box(paths: &Paths) -> Result<()> {
    let mut config = paths.load_config().into_diagnostic()?;
    if config.box_name.is_empty() {
        return Err(miette!("choose the box first"));
    }
    let (agent, route) = agent(paths, &config.box_name)?;
    let code = login::start(&agent, &route.name).map_err(report)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", code.prompt()).into_diagnostic()?;
    out.flush().into_diagnostic()?;
    drop(out);
    if io::stderr().is_terminal() {
        eprintln!("Open {} and enter {}.", code.link(), code.user_code);
    }
    let token = login::finish(&agent, &route.name, &code).map_err(report)?;
    let made = login::credentials(&agent, &route.name, &token, &host_name()).map_err(report)?;
    let mut secrets = paths.load_secrets().into_diagnostic()?;
    // An app that made nothing this time keeps what it had.
    if let Some(cloud) = &made.cloud {
        secrets.cloud = Some(cloud.secret.clone());
        config.cloud = Some(Account {
            login: cloud.user.clone(),
            user: cloud.user.clone(),
        });
    }
    if let Some(git) = &made.git {
        secrets.git = Some(git.secret.clone());
        config.git = Some(Account {
            login: git.user.clone(),
            user: git.user.clone(),
        });
    } else if made.git_off {
        config.git = None;
        secrets.git = None;
    }
    paths.save_secrets(&secrets).into_diagnostic()?;
    paths.save_config(&config).into_diagnostic()?;
    for problem in &made.problems {
        tracing::warn!("{problem}");
    }
    println!(
        "{}",
        serde_json::json!({
            "cloud": made.cloud.map(|c| c.user),
            "git": made.git.map(|g| g.user),
            "gitOff": made.git_off,
            "problems": made.problems,
        })
    );
    Ok(())
}

/// One account with what is on standard input: LosOS cloud with the
/// account's password, which buys an app password of this computer's,
/// or LosOS Repos with a token made in its settings, kept as it is.
pub fn sign_in(paths: &Paths, which: &str, login: &str) -> Result<()> {
    let mut config = paths.load_config().into_diagnostic()?;
    if config.box_name.is_empty() {
        return Err(miette!("choose the box first"));
    }
    let mut secret = String::new();
    io::stdin().read_to_string(&mut secret).into_diagnostic()?;
    let secret = secret.trim_end_matches(['\n', '\r']);
    let (agent, route) = agent(paths, &config.box_name)?;
    let mut secrets = paths.load_secrets().into_diagnostic()?;
    if which == "cloud" {
        let (app_password, account) =
            cloud::sign_in(&agent, &cloud::base(&route.name), login.trim(), secret)
                .map_err(report)?;
        secrets.cloud = Some(app_password);
        config.cloud = Some(account);
    } else {
        let token = secret.trim();
        let user = forge::check_token(&agent, &forge::base(&route.name), token).map_err(report)?;
        secrets.git = Some(token.to_owned());
        config.git = Some(Account {
            login: user.clone(),
            user,
        });
    }
    paths.save_secrets(&secrets).into_diagnostic()?;
    paths.save_config(&config).into_diagnostic()
}

/// Forgets an account. The cloud's app password is revoked on the box
/// when the box can be reached; a Git token stays listed in LosOS Repos'
/// settings, where the person removes it, and a new sign-in from this
/// computer replaces it.
pub fn sign_out(paths: &Paths, which: &str) -> Result<()> {
    let mut config = paths.load_config().into_diagnostic()?;
    let mut secrets = paths.load_secrets().into_diagnostic()?;
    if which == "cloud" {
        if let (Some(account), Some(password)) = (&config.cloud, &secrets.cloud) {
            if let Ok((agent, route)) = agent(paths, &config.box_name) {
                let _ =
                    cloud::sign_out(&agent, &cloud::base(&route.name), &account.login, password);
            }
        }
        config.cloud = None;
        secrets.cloud = None;
    } else {
        config.git = None;
        secrets.git = None;
    }
    paths.save_secrets(&secrets).into_diagnostic()?;
    paths.save_config(&config).into_diagnostic()
}
