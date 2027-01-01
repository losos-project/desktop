//! aria2's options: the daemon's own, and those each download is added
//! with.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::Job;

/// The options one download is added with: where it goes and what is
/// sent for it.
pub(super) fn add_options(job: &Job) -> Value {
    let dir = job.path.parent().unwrap_or(Path::new("."));
    let name = job.path.file_name().unwrap_or_default();
    let mut options = json!({
        "dir": dir.to_string_lossy(),
        "out": name.to_string_lossy(),
        // The empty file reserving the name is ours to write over.
        "allow-overwrite": "true",
        "user-agent": job.user_agent,
    });
    // The Cookie header goes to `uri`'s host only: WebKit already
    // followed the redirects, so aria2 asks for the final address.
    if let Some(cookie) = &job.cookie {
        options["header"] = json!([format!("Cookie: {cookie}")]);
    }
    if let Some(referer) = &job.referer {
        options["referer"] = json!(referer);
    }
    options
}

/// aria2c's command line, past its configuration file.
pub(super) fn daemon_args(
    port: u16,
    (split, per_server): (usize, usize),
    parent: u32,
) -> Vec<String> {
    vec![
        "--enable-rpc=true".into(),
        format!("--rpc-listen-port={port}"),
        // Loopback only: nothing off this computer reaches it.
        "--rpc-listen-all=false".into(),
        format!("--stop-with-process={parent}"),
        format!("--split={split}"),
        format!("--max-connection-per-server={per_server}"),
        // aria2 splits nothing under twice this, and its default (20 MiB)
        // would keep a file of tens of megabytes on one connection.
        "--min-split-size=1M".into(),
        // Danube names every file; aria2 must not rename one.
        "--auto-file-renaming=false".into(),
        // No space set aside first: on a file system without fallocate,
        // aria2's default writes the whole file with zeros before the
        // first byte arrives.
        "--file-allocation=none".into(),
        "--max-tries=5".into(),
        "--retry-wait=2".into(),
        // Nothing on a terminal and no log file: Danube reports progress,
        // and its own log says what went wrong.
        "--quiet=true".into(),
        "--console-log-level=error".into(),
        "--summary-interval=0".into(),
        "--show-console-readout=false".into(),
        // No session saved for aria2 to resume on its own later: a
        // download Danube did not finish is removed.
        "--force-save=false".into(),
    ]
}

/// The certificate authorities WebKit trusts (glib-networking reads the
/// system's bundle), for aria2 to trust the same ones.
pub(super) fn ca_certificate() -> Option<String> {
    ["SSL_CERT_FILE", "NIX_SSL_CERT_FILE"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain([PathBuf::from("/etc/ssl/certs/ca-certificates.crt")])
        .find(|p| p.is_file())
        .map(|p| format!("--ca-certificate={}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_carry_what_webkit_would_send() {
        let job = Job {
            id: 1,
            uri: "https://files.example/a.iso".into(),
            path: "/home/u/Downloads/a (1).iso".into(),
            cookie: Some("s=1; t=2".into()),
            referer: Some("https://files.example/".into()),
            user_agent: "Danube".into(),
        };
        let options = add_options(&job);
        assert_eq!(options["dir"], "/home/u/Downloads");
        assert_eq!(options["out"], "a (1).iso");
        assert_eq!(options["header"], json!(["Cookie: s=1; t=2"]));
        assert_eq!(options["referer"], "https://files.example/");
        let bare = add_options(&Job {
            cookie: None,
            referer: None,
            ..job
        });
        assert!(bare.get("header").is_none() && bare.get("referer").is_none());
    }

    #[test]
    fn the_daemon_listens_on_loopback_and_dies_with_danube() {
        let args = daemon_args(6800, (8, 8), 42);
        assert!(args.contains(&"--rpc-listen-all=false".to_owned()));
        assert!(args.contains(&"--stop-with-process=42".to_owned()));
        assert!(args.contains(&"--max-connection-per-server=8".to_owned()));
        assert!(!args.iter().any(|a| a.contains("secret")));
    }
}
