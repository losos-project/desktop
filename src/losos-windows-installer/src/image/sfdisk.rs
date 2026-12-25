//! Running sfdisk, which stands in for Windows' partition table calls.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use miette::{IntoDiagnostic, Result, WrapErr, bail};

pub(super) fn sfdisk(args: &[&str], path: &Path, input: Option<&str>) -> Result<String> {
    let mut child = Command::new("sfdisk")
        .args(args)
        .arg(path)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .into_diagnostic()
        .wrap_err("could not run sfdisk")?;
    if let Some(text) = input {
        child
            .stdin
            .take()
            .expect("piped")
            .write_all(text.as_bytes())
            .into_diagnostic()?;
    }
    let out = child.wait_with_output().into_diagnostic()?;
    if !out.status.success() {
        bail!(
            "sfdisk {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    String::from_utf8(out.stdout).into_diagnostic()
}
