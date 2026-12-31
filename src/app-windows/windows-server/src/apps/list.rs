//! Reading the Start menu's apps from Windows.

use app_server_core::Locked;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

use super::opens::Opens;
use super::{App, Apps};

/// Windows' own words for folders that app ids start with, by GUID, and
/// the variable that names where each is.
struct Folders;

impl Folders {
    fn variable(guid: &str) -> Option<&'static str> {
        Some(match guid.to_ascii_uppercase().as_str() {
            "6D809377-6AF0-444B-8957-A3773F02200E" => "ProgramW6432",
            "7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E" => "ProgramFiles(x86)",
            "905E63B6-C1BF-494E-B29C-65B732D3D21A" => "ProgramFiles",
            "F38BF404-1D43-42F2-9305-67DE0B28FC23" => "SystemRoot",
            "F1B32785-6FBA-4FCF-9D55-7B8E7F157091" => "LOCALAPPDATA",
            "3EB685DB-65F9-4CF6-A03A-E3EF65729F3D" => "APPDATA",
            "62AB5D82-FDC1-4DC3-A9DD-070D1D495D97" => "ProgramData",
            _ => return None,
        })
    }

    /// `{GUID}\rest` as the folder the GUID names, and the rest after it.
    fn expand(target: &str) -> String {
        let Some((guid, rest)) = target.strip_prefix('{').and_then(|t| t.split_once('}')) else {
            return target.to_owned();
        };
        let system = |name: &str| std::env::var(name).ok();
        match guid.to_ascii_uppercase().as_str() {
            "1AC14E77-02E7-4E5D-B744-2EB1AE5198B7" => {
                system("SystemRoot").map(|root| format!("{root}\\System32{rest}"))
            }
            "D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27" => {
                system("SystemRoot").map(|root| format!("{root}\\SysWOW64{rest}"))
            }
            other => Self::variable(other)
                .and_then(system)
                .map(|folder| format!("{folder}{rest}")),
        }
        .unwrap_or_else(|| target.to_owned())
    }
}

impl Apps {
    /// The apps, read from Windows at most once a minute.
    pub fn table(&self) -> Vec<App> {
        let mut cache = self.table.locked();
        if let Some((at, apps)) = cache.as_ref() {
            if at.elapsed() < Duration::from_mins(1) {
                return apps.clone();
            }
        }
        let apps = Self::read().unwrap_or_else(|e| {
            eprintln!("listing apps: {e}");
            cache.as_ref().map_or_else(Vec::new, |(_, a)| a.clone())
        });
        *cache = Some((std::time::Instant::now(), apps.clone()));
        apps
    }

    fn read() -> Result<Vec<App>, String> {
        // Some programs, such as Word, are listed under a name of their own.
        // Where they are is in the shortcut.
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $paths = @{}; \
                      $folder = (New-Object -ComObject Shell.Application)\
                      .NameSpace('shell:AppsFolder'); \
                      foreach ($app in $folder.Items()) { $paths[$app.Path] = \
                      $app.ExtendedProperty('System.Link.TargetParsingPath') }; \
                      ConvertTo-Json -Compress -InputObject @(Get-StartApps | \
                      Select-Object Name, AppID, \
                      @{ Name = 'Path'; Expression = { $paths[$_.AppID] } })";
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            // No console window to flash up on the guest's screen.
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| format!("starting PowerShell: {e}"))?;
        let listed: Vec<serde_json::Value> =
            serde_json::from_slice(&output.stdout).map_err(|e| format!("reading apps: {e}"))?;
        let opens = Opens::registered();
        let mut apps: Vec<App> = Vec::new();
        for entry in &listed {
            let (Some(name), Some(target)) = (entry["Name"].as_str(), entry["AppID"].as_str())
            else {
                continue;
            };
            let mut id = Self::sanitize(target);
            // Two entries can name one program; the later is told apart.
            let mut n = 1;
            while apps.iter().any(|a| a.id == id) {
                n += 1;
                id = format!("{}.{n}", Self::sanitize(target));
            }
            let is_program = |p: &String| p.to_lowercase().ends_with(".exe");
            let path = entry["Path"]
                .as_str()
                .map(str::to_owned)
                .filter(is_program)
                .or_else(|| Some(Folders::expand(target)).filter(is_program))
                .filter(|_| !target.contains('!'));
            apps.push(App {
                id,
                name: name.to_owned(),
                target: target.to_owned(),
                opens: path.as_deref().map_or_else(Vec::new, |p| opens.of(p)),
                path,
            });
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        Ok(apps)
    }
}
