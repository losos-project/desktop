//! The command line's options, and what they are when it does not say.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use app_windows_protocol as protocol;

use crate::link::Target;

#[derive(Clone)]
pub struct Options {
    pub target: Target,
    pub prefix: String,
    pub name: String,
    pub exec: Vec<String>,
    pub wait: Duration,
    pub hardware: bool,
}

impl Options {
    /// What `connect` gives, trying again while the guest is still starting.
    pub fn waiting<T>(&self, connect: fn(&Target) -> Result<T, String>) -> Result<T, String> {
        let started = Instant::now();
        loop {
            match connect(&self.target) {
                Ok(connected) => return Ok(connected),
                Err(e) if started.elapsed() < self.wait && !e.contains("refused:") => {
                    eprintln!("app-windows: {e}; trying again");
                    thread::sleep(Duration::from_secs(2));
                }
                Err(e) => return Err(e),
            }
        }
    }
}

pub fn usage() -> ExitCode {
    eprintln!(
        "usage: app-windows [--server HOST:PORT] [--token-file PATH] [--prefix NAME] [--name NAME]"
    );
    eprintln!("                   [--exec COMMAND] [--wait SECONDS] [--software]");
    eprintln!("                   show | apps | files | open ID [FILE] | open-file FILE");
    eprintln!("                   | record SCRIPT OUT | replay FILE [SPEED] | send FILE... | watch DIR [EXTENSION...]");
    ExitCode::from(2)
}

fn config_home() -> PathBuf {
    match std::env::var_os("XDG_CONFIG_HOME") {
        Some(d) if !d.is_empty() => d.into(),
        _ => Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".config"),
    }
}

pub fn parse(args: &mut Vec<String>) -> Result<Options, String> {
    let mut server = format!("127.0.0.1:{}", protocol::DEFAULT_PORT);
    let mut token_file = None;
    let mut prefix = "macos".to_owned();
    let mut name = "macOS".to_owned();
    let mut exec = None;
    let mut wait = Duration::from_mins(2);
    let mut hardware = true;
    let mut rest = Vec::new();
    let mut it = std::mem::take(args).into_iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--server" => server = value()?,
            "--token-file" => token_file = Some(PathBuf::from(value()?)),
            "--prefix" => prefix = value()?,
            "--name" => name = value()?,
            "--exec" => exec = Some(value()?.split_whitespace().map(str::to_owned).collect()),
            "--wait" => {
                wait = Duration::from_secs(value()?.parse().map_err(|e| format!("--wait: {e}"))?);
            }
            "--software" => hardware = false,
            _ => rest.push(arg),
        }
    }
    *args = rest;
    // The prefix becomes part of file names and app ids.
    if prefix.is_empty()
        || !prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(format!(
            "--prefix {prefix:?}: letters, digits and dashes only"
        ));
    }
    let token_file = token_file.unwrap_or_else(|| {
        config_home()
            .join("app-windows")
            .join(&prefix)
            .join("token")
    });
    let exec = if let Some(e) = exec {
        e
    } else {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        vec![
            me.to_string_lossy().into_owned(),
            "--server".into(),
            server.clone(),
            "--token-file".into(),
            token_file.to_string_lossy().into_owned(),
            "--prefix".into(),
            prefix.clone(),
            "--name".into(),
            name.clone(),
        ]
    };
    Ok(Options {
        target: Target { server, token_file },
        prefix,
        name,
        exec,
        wait,
        hardware,
    })
}
