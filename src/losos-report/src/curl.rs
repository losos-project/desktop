//! GitHub reached with curl, as everywhere in the installer and the image.
//!
//! The token goes to curl on stdin, as a config line, never on its command
//! line, where any process could read it. A JSON body goes through a file
//! only this user can read: it can be 60 KB, and it is the person's.
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use losos_report_core::{Call, FormFields, Transport};
use serde_json::Value;

/// A [`Transport`] that runs curl for each request, and sleeps between
/// polls a quarter of a second at a time so a cancel is seen quickly.
pub struct Curl<'a> {
    /// A private directory for the request bodies.
    pub scratch: &'a Path,
    pub cancel: &'a AtomicBool,
}

impl Curl<'_> {
    /// Runs curl with `args` and the token, if any, and reads the status and
    /// the JSON that came back.
    fn run(&self, args: &[String], token: Option<&str>) -> Result<(u16, Value), String> {
        let mut child = Command::new("curl")
            .args([
                "--silent",
                "--show-error",
                "--location",
                "--max-time",
                "60",
                "--config",
                "-",
                "--write-out",
                "\n%{http_code}",
                "--header",
                "X-GitHub-Api-Version: 2022-11-28",
            ])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("curl: {e}"))?;
        let config = match token {
            Some(token) => format!("header = \"Authorization: Bearer {token}\"\n"),
            None => String::new(),
        };
        child
            .stdin
            .take()
            .expect("piped")
            .write_all(config.as_bytes())
            .map_err(|e| format!("curl: {e}"))?;
        let output = child.wait_with_output().map_err(|e| format!("curl: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "GitHub could not be reached: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let (answer, status) = text.rsplit_once('\n').unwrap_or(("", &text));
        let status = status.trim().parse().unwrap_or(0);
        Ok((status, serde_json::from_str(answer).unwrap_or(Value::Null)))
    }

    /// Posts `body` as JSON to `url` with `token`, through a private file.
    fn post_json(&self, url: &str, body: &Value, token: &str) -> Result<(u16, Value), String> {
        let path = self.scratch.join("report.json");
        let written = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut file| file.write_all(body.to_string().as_bytes()));
        written.map_err(|e| format!("{}: {e}", path.display()))?;
        let args = [
            "--header",
            "Accept: application/vnd.github+json",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
        ]
        .map(str::to_owned);
        let mut args = args.to_vec();
        args.push(format!("@{}", path.display()));
        args.push(url.to_owned());
        let answer = self.run(&args, Some(token));
        let _ = fs::remove_file(&path);
        answer
    }
}

impl Transport for Curl<'_> {
    fn call(&mut self, call: &Call) -> Result<(u16, Value), String> {
        match call {
            // The sign-in endpoints answer in form encoding unless asked
            // for JSON.
            Call::Form { url, fields } => self.run(
                &[
                    "--header".into(),
                    "Accept: application/json".into(),
                    "--data".into(),
                    fields.form_encoded(),
                    url.clone(),
                ],
                None,
            ),
            Call::Get { url, query, token } => self.run(
                &[
                    "--header".into(),
                    "Accept: application/vnd.github+json".into(),
                    format!("{url}?{}", query.form_encoded()),
                ],
                Some(token),
            ),
            Call::Post { url, body, token } => self.post_json(url, body, token),
        }
    }

    fn wait(&mut self, secs: u64) -> bool {
        let until = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < until {
            if self.cancel.load(Ordering::Acquire) {
                return false;
            }
            thread::sleep(Duration::from_millis(250));
        }
        !self.cancel.load(Ordering::Acquire)
    }
}
