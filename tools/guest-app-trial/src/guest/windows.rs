//! Windows, with the packages of winget.

use std::{path::Path, process::Command};

use app_trial::Failure;

use super::{Guest, Own, run::Run};

pub struct Windows;

impl Windows {
    fn winget(args: &[&str], package: &str, minutes: u64) -> Result<String, Failure> {
        let mut command = Command::new("winget");
        command.args(args).args(["--exact", "--id", package]);
        Run::within(&mut command, minutes)
    }

    fn powershell(script: &str) -> Result<String, Failure> {
        let utf8 = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; ";
        let mut command = Command::new("powershell.exe");
        command
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!("{utf8}{script}"));
        Run::within(&mut command, 2)
    }

    /// The word after the package's name in winget's table.
    pub fn version(table: &str, package: &str) -> Option<String> {
        table.lines().find_map(|line| {
            let mut words = line.split_whitespace();
            words.find(|word| *word == package)?;
            words.next().map(str::to_owned)
        })
    }
}

impl Guest for Windows {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn known(&self) -> &'static str {
        "Notepad"
    }

    /// A package that asks for an agreement isn't installed: nobody is here
    /// to give one.
    fn install(&self, package: &str) -> Result<String, Failure> {
        let quiet = [
            "install",
            "--source",
            "winget",
            "--silent",
            "--disable-interactivity",
        ];
        let installed = Self::winget(&quiet, package, 10);
        // The other source, Microsoft's Store, asks for an agreement as well.
        let list = ["list", "--source", "winget", "--disable-interactivity"];
        let listed = Self::winget(&list, package, 2);
        // One that the runner has already is no failure.
        if let (Err(failure), Err(_)) = (installed, &listed) {
            return Err(failure);
        }
        let version = listed.ok();
        let version = version.and_then(|table| Self::version(&table, package));
        Ok(version.unwrap_or_else(|| "unknown".to_owned()))
    }

    fn open(&self, _id: &str, name: &str) -> Result<(), Failure> {
        // As the Start menu does it.
        let name = name.replace('\'', "''");
        let script = format!(
            "$app = Get-StartApps | Where-Object Name -eq '{name}' | Select-Object -First 1; \
             explorer.exe \"shell:AppsFolder\\$($app.AppID)\"; exit 0"
        );
        Self::powershell(&script).map(drop)
    }

    fn windows(&self) -> Result<Vec<Own>, Failure> {
        let script = "Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and \
                      $_.Path -notlike \"$env:SystemRoot\\*\" } | \
                      ForEach-Object { \"$($_.Id)`t$($_.MainWindowTitle)\" }";
        Ok(Self::powershell(script)?
            .lines()
            .filter_map(Own::read)
            .collect())
    }

    fn end(&self, window: &Own) {
        let process = window.process().to_string();
        let mut command = Command::new("taskkill.exe");
        let _ = Run::within(command.args(["/F", "/T", "/PID", &process]), 1);
    }

    /// The server names a program without an entry in the Start menu by its
    /// file.
    fn is_systems(&self, app: &str) -> bool {
        let Some(root) = std::env::var_os("SystemRoot") else {
            return false;
        };
        let root = Path::new(&root);
        let is_program = Path::new(app).extension().is_some_and(|end| end == "exe");
        let folders = [root.join("System32"), root.to_owned()];
        is_program && folders.iter().any(|folder| folder.join(app).exists())
    }
}
