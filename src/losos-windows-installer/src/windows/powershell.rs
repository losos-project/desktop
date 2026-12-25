//! Running Windows' own programs, and `PowerShell` for the Storage and
//! `BitLocker` calls.
use std::path::PathBuf;
use std::process::Command;

use miette::{IntoDiagnostic, Result, WrapErr, bail};

/// A program of Windows by its whole path: a bare name is looked for first
/// beside this installer, which runs as administrator, and Downloads may
/// hold anything.
pub(super) fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root)
        .join("System32")
        .join(format!("{name}.exe"))
}

pub(super) fn powershell(script: &str) -> Result<serde_json::Value> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let exe = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let wrapped = format!(
        "$ErrorActionPreference = 'Stop'; [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
         & {{ {script} }} | ConvertTo-Json -Compress -Depth 3"
    );
    let out = Command::new(exe)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
        ])
        .arg(&wrapped)
        .output()
        .into_diagnostic()
        .wrap_err("could not run PowerShell")?;
    if !out.status.success() {
        bail!(
            "PowerShell failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&out.stdout);
    if text.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(text.trim())
        .into_diagnostic()
        .wrap_err_with(|| format!("PowerShell printed {text}"))
}
