//! Downloading with curl.
use std::path::{Path, PathBuf};
use std::process::Command;

use miette::{IntoDiagnostic, Result, WrapErr, bail};

/// Downloads `url` to `path`, resuming whatever an earlier attempt left
/// there.
pub(super) fn download(url: &str, path: &Path) -> Result<()> {
    // -C - resumes; --retry-all-errors covers a connection the redirect
    // target drops halfway. curl's own progress meter is the progress shown.
    // The address comes from an index nothing signed: only a web address,
    // and given as curl's `--url`, so that one starting with `-` is a
    // value and not an option (`-K`, `--output`).
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        bail!("{url} is not a web address");
    }
    let status = Command::new(curl())
        .args(["-fL", "--retry", "5", "--retry-all-errors", "-C", "-", "-o"])
        .arg(path)
        .arg("--url")
        .arg(url)
        .status()
        .into_diagnostic()
        .wrap_err("could not run curl")?;
    // A finished file makes curl's resume fail with "range not satisfiable"
    // (exit 33) rather than succeed.
    let was_whole = status.code() == Some(33) && path.is_file();
    if !status.success() && !was_whole {
        bail!("downloading {url} failed ({status})");
    }
    Ok(())
}

/// Windows 10 1803 and later carry curl; a path rather than a bare name, so
/// a curl.exe in the working directory is not the one run.
fn curl() -> PathBuf {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root).join("System32").join("curl.exe")
    } else {
        PathBuf::from("curl")
    }
}
