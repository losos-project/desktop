//! Running git, with what a push needs in its environment.

use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use super::Forge;
use crate::{cloud::basic, Error};

impl Forge<'_> {
    /// The environment git pushes with.
    pub(super) fn env(&self) -> Vec<(String, String)> {
        let address = match self.route.address {
            std::net::IpAddr::V6(v6) => format!("[{v6}]"),
            std::net::IpAddr::V4(v4) => v4.to_string(),
        };
        let config = [
            (
                "http.extraHeader",
                format!("Authorization: {}", basic(&self.user, &self.token)),
            ),
            ("http.sslCAInfo", self.cert_file.display().to_string()),
            (
                "http.curloptResolve",
                format!("{}:443:{address}", self.route.name),
            ),
            ("credential.helper", String::new()),
            ("core.hooksPath", "/dev/null".to_owned()),
            // Or git runs itself in the submodules, if the person set it to.
            ("push.recurseSubmodules", "no".to_owned()),
        ];
        let mut env = vec![
            ("GIT_TERMINAL_PROMPT".to_owned(), "0".to_owned()),
            ("GIT_CONFIG_COUNT".to_owned(), config.len().to_string()),
        ];
        for (i, (key, value)) in config.into_iter().enumerate() {
            env.push((format!("GIT_CONFIG_KEY_{i}"), key.to_owned()));
            env.push((format!("GIT_CONFIG_VALUE_{i}"), value));
        }
        env
    }
}

/// Who the backups' own commits are by.
pub(crate) fn ident(host: &str) -> [(String, String); 4] {
    [
        ("GIT_AUTHOR_NAME".to_owned(), "LosOS backup".to_owned()),
        ("GIT_AUTHOR_EMAIL".to_owned(), format!("backup@{host}")),
        ("GIT_COMMITTER_NAME".to_owned(), "LosOS backup".to_owned()),
        ("GIT_COMMITTER_EMAIL".to_owned(), format!("backup@{host}")),
    ]
}

/// Runs git in `dir` with `env` added, and returns what it printed.
pub(crate) fn git(dir: &Path, args: &[&str], env: &[(String, String)]) -> Result<String, Error> {
    let out = git_bytes(dir, args, env, None)?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// [`git`], with `input` on its standard input and its output as it is.
pub(crate) fn git_bytes(
    dir: &Path,
    args: &[&str],
    env: &[(String, String)],
    input: Option<&[u8]>,
) -> Result<Vec<u8>, Error> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .envs(env.iter().map(|(k, v)| (k, v)))
        // The box's certificate is the only CA, which these would replace.
        .env_remove("GIT_SSL_CAINFO")
        .env_remove("GIT_SSL_CAPATH")
        .env_remove("GIT_SSL_NO_VERIFY")
        // The box is reached at the address the run goes through, which
        // a proxy could not reach.
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .env_remove("HTTPS_PROXY")
        .env_remove("all_proxy")
        .env_remove("ALL_PROXY")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::new(format!("cannot run git: {e}")))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        // Written whole before reading: update-index reads all of its
        // input before it prints anything.
        stdin.write_all(input)?;
    }
    let output = child.wait_with_output()?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .unwrap_or("no reason given");
        Err(Error::new(format!("git {} failed: {reason}", args[0])))
    }
}
