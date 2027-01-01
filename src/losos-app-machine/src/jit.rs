//! Whether an app may make machine code while it runs (docs/jit.md).

use std::path::Path;

use crate::permissions::Permissions;
use crate::request::Request;

/// Flatpak's sandbox keeps an app from it unless `flatpak run` says
/// `--allow=jit`. Browsers, Java and Electron are slow or do not start
/// without. They are known by what an app ships, never by its name. Any other
/// app that needs it has a file in `nixos/flatpak-exceptions`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Jit {
    Allowed,
    Refused,
}

impl Jit {
    /// The person's choice, or else what the app is.
    pub fn of(permissions: &Permissions, request: &Request) -> Self {
        let typed = |option| request.has(option);
        let given = permissions.changed("features", "jit") || typed("--allow=jit");
        let taken = permissions.changed("features", "!jit") || typed("--disallow=jit");
        if given {
            Self::Allowed
        } else if taken {
            Self::Refused
        } else {
            Self::needed(permissions)
        }
    }

    /// What the app has when nobody said otherwise.
    pub fn needed(permissions: &Permissions) -> Self {
        let app = permissions.location();
        let entries = app.join("export/share/applications");
        let excepted = permissions.excepted("features", "jit");
        if excepted || Self::browser(&entries) || Self::engine(app) {
            Self::Allowed
        } else {
            Self::Refused
        }
    }

    /// How `flatpak losos-jit` says it.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Allowed => "yes",
            Self::Refused => "no",
        }
    }

    /// The options of `flatpak run` that say so. One is always there: an
    /// app's own metadata may ask for it, and does not get it by that.
    pub fn options(self, permissions: &Permissions) -> Vec<String> {
        if self == Self::Allowed {
            return vec!["--allow=jit".into()];
        }
        let theirs = |name| {
            let mut variables = permissions.values("Environment");
            variables.find_map(|(variable, value)| (variable == name).then_some(value))
        };
        let mut options = vec!["--disallow=jit".into()];
        for (name, value) in Self::without() {
            if theirs(name).is_none() {
                options.push(format!("--env={name}={value}"));
            }
        }
        for (name, flag) in Self::flags() {
            let before = theirs(name).map(|flags| format!("{flags} "));
            options.push(format!("--env={name}={}{flag}", before.unwrap_or_default()));
        }
        options
    }

    /// What tells engines and drivers to do without. An app's own setting
    /// and the person's win.
    const fn without() -> [(&'static str, &'static str); 6] {
        [
            // Mesa on the processor, where there is no card for the app.
            ("GALLIUM_DRIVER", "softpipe"),
            ("DRAW_USE_LLVM", "0"),
            ("VK_LOADER_DRIVERS_DISABLE", "lvp_icd*"),
            // NVIDIA's OpenGL, which else rewrites itself.
            ("__GL_WRITE_TEXT_SECTION", "0"),
            // GStreamer's filters, and Guile.
            ("ORC_CODE", "backup"),
            ("GUILE_JIT_THRESHOLD", "-1"),
        ]
    }

    /// The same as flags, which go after the app's own.
    const fn flags() -> [(&'static str, &'static str); 2] {
        [
            ("NODE_OPTIONS", "--jitless"),
            ("QTWEBENGINE_CHROMIUM_FLAGS", "--js-flags=--jitless"),
        ]
    }

    /// Whether one of the app's entries in the menu is a web browser's.
    fn browser(entries: &Path) -> bool {
        let entries = std::fs::read_dir(entries).into_iter().flatten().flatten();
        entries
            .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
            .any(|entry| {
                let mut lines = entry.lines();
                let categories = lines.find_map(|line| line.strip_prefix("Categories="));
                categories.is_some_and(|all| all.split(';').any(|one| one == "WebBrowser"))
            })
    }

    /// Whether the app ships Java, Chromium as Electron has it, or Firefox's
    /// engine, anywhere in `folder`.
    fn engine(folder: &Path) -> bool {
        let mut folders = vec![folder.to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                match entry.file_name().to_str() {
                    Some("libjvm.so" | "libxul.so") => return true,
                    // Qt's WebEngine has them too, and can do without.
                    Some("v8_context_snapshot.bin" | "snapshot_blob.bin")
                        if !folder.join("qtwebengine_resources.pak").exists() =>
                    {
                        return true;
                    }
                    _ if entry.file_type().is_ok_and(|kind| kind.is_dir()) => {
                        folders.push(entry.path());
                    }
                    _ => {}
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
