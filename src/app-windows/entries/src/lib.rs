//! The guest's apps as the host's own: a desktop entry and an icon for
//! each, in the person's applications and icons folders, so the app grid
//! and the command palette list them beside everything else.
//!
//! Each entry's name is `<prefix>.<app id>.desktop`, and its windows carry
//! the same `<prefix>.<app id>` as their app id, which is how the desktop
//! pairs a window with its entry. Entries with the prefix that the guest no
//! longer lists are removed, and nothing else is touched.

#[cfg(test)]
mod tests;
mod types;

use std::path::{Path, PathBuf};

use app_windows_protocol::AppInfo;
use base64::Engine;

pub use types::Types;

pub struct Places {
    pub applications: PathBuf,
    pub icons: PathBuf,
}

impl Places {
    /// `$XDG_DATA_HOME/applications` and the hicolor theme's 128 px apps.
    ///
    /// # Errors
    /// Without `HOME`, when `XDG_DATA_HOME` is not set either.
    pub fn of_this_user() -> Result<Self, String> {
        let data = match std::env::var_os("XDG_DATA_HOME") {
            Some(d) if !d.is_empty() => PathBuf::from(d),
            _ => {
                Path::new(&std::env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share")
            }
        };
        Ok(Places {
            applications: data.join("applications"),
            icons: data.join("icons/hicolor/128x128/apps"),
        })
    }
}

/// The app id a guest app's windows and entry share.
#[must_use]
pub fn app_id(prefix: &str, app: &str) -> String {
    format!("{prefix}.{app}")
}

/// A desktop entry's value with its reserved characters escaped.
fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}

/// One argument of `Exec=`, quoted as the specification asks.
fn quote(arg: &str) -> String {
    if arg
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_./=:".contains(c))
    {
        return arg.to_owned();
    }
    let mut out = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out.replace('%', "%%")
}

/// An app that opens files is started by Router (docs/router.md), which
/// brings the file to the guest. Router knows only the systems this computer
/// runs itself, each by its own program, so an app of any other guest is
/// started by `exec`, without a file.
#[must_use]
pub fn entry(prefix: &str, guest: &str, exec: &[String], app: &AppInfo, types: &Types) -> String {
    let id = app_id(prefix, &app.id);
    let routed = matches!(exec, [program]
        if program.strip_suffix("-app-support").unwrap_or(program) == prefix);
    let opens = if routed {
        types.of(&app.opens)
    } else {
        Vec::new()
    };
    let command = if opens.is_empty() {
        let mut command: Vec<String> = exec.iter().map(|a| quote(a)).collect();
        command.push(format!("open {}", quote(&app.id)));
        command.join(" ")
    } else {
        format!("losos-router in {prefix} {} %f", quote(&app.id))
    };
    let opens = opens.iter().map(|one| format!("{one};"));
    let opens = opens.collect::<String>();
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Comment={guest} app\n\
         Exec={exec}\n\
         Icon={id}\n\
         StartupWMClass={id}\n\
         Categories=Utility;\n\
         X-App-Windows-Guest={guest}\n\
         MimeType={opens}\n",
        name = escape(&app.name),
        guest = escape(guest),
        exec = command,
    )
}

/// Writes an entry and icon for every app, and removes the ones for apps
/// that are gone. Returns how many entries there are.
///
/// # Errors
/// If a folder or a file in it cannot be written.
pub fn sync(
    places: &Places,
    prefix: &str,
    guest: &str,
    exec: &[String],
    apps: &[AppInfo],
) -> Result<usize, String> {
    std::fs::create_dir_all(&places.applications).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&places.icons).map_err(|e| e.to_string())?;
    let types = Types::here();
    let mut keep = std::collections::HashSet::new();
    for app in apps {
        // Bundle identifiers are reverse DNS; anything that would leave the
        // folder or confuse a desktop file name is not one.
        if app.id.is_empty()
            || !app
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        {
            continue;
        }
        let id = app_id(prefix, &app.id);
        write_if_changed(
            &places.applications.join(format!("{id}.desktop")),
            entry(prefix, guest, exec, app, &types).as_bytes(),
        )?;
        if let Some(icon) = app
            .icon
            .as_deref()
            .and_then(|i| base64::engine::general_purpose::STANDARD.decode(i).ok())
        {
            write_if_changed(&places.icons.join(format!("{id}.png")), &icon)?;
        }
        keep.insert(id);
    }
    for (folder, extension) in [(&places.applications, "desktop"), (&places.icons, "png")] {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for file in entries.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(&format!(".{extension}")) else {
                continue;
            };
            if id.starts_with(&format!("{prefix}.")) && !keep.contains(id) {
                let _ = std::fs::remove_file(file.path());
            }
        }
    }
    Ok(keep.len())
}

/// Writes a file only when its contents change, so the desktop's file
/// watchers do not reload every entry each time the guest is asked.
fn write_if_changed(path: &Path, contents: &[u8]) -> Result<(), String> {
    if std::fs::read(path).is_ok_and(|old| old == contents) {
        return Ok(());
    }
    let temporary = path.with_extension("new");
    std::fs::write(&temporary, contents).map_err(|e| format!("{}: {e}", temporary.display()))?;
    std::fs::rename(&temporary, path).map_err(|e| format!("{}: {e}", path.display()))
}
