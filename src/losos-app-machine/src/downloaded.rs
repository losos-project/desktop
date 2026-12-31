//! What came to the computer as a file, and so opens apart from the rest.

use std::path::{Path, PathBuf};

use crate::documents::Documents;
use crate::person::Person;
use crate::request::Request;
use crate::tool::{Tool, Tools};

/// Why an app opens in a container, which has a kernel of its own
/// ([`crate::machine::Machine`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Downloaded {
    /// The app: it was installed from a file and from no store the computer
    /// knows. It opens so each time, and keeps its data.
    App,
    /// A file the app is opened with. The app finds that file and nothing
    /// else of the person's or its own, and what it leaves is thrown away.
    File,
}

impl Downloaded {
    /// None for an installed app without a downloaded file.
    pub fn of(tools: &Tools, person: &Person, request: &Request) -> Option<Self> {
        let files = if request.forwards_files() {
            Documents::files(&request.arguments)
        } else {
            Vec::new()
        };
        let places = Places::of(person, request);
        if files.iter().any(|file| places.downloaded(Path::new(file))) {
            return Some(Self::File);
        }
        Self::came_as_a_file(tools, person, request).then_some(Self::App)
    }

    /// Whether the app has its data and its names on the bus.
    pub const fn keeps_data(self) -> bool {
        matches!(self, Self::App)
    }

    /// Flatpak installs such an app from a remote it makes for it alone,
    /// and marks that as none to list apps of.
    fn came_as_a_file(tools: &Tools, person: &Person, request: &Request) -> bool {
        let installations = [PathBuf::from("/var/lib/flatpak"), person.installation()];
        let configs = installations.map(|folder| {
            let config = std::fs::read_to_string(folder.join("repo/config"));
            config.unwrap_or_default()
        });
        let remotes: Vec<_> = configs
            .iter()
            .flat_map(|text| Self::unlisted(text))
            .collect();
        if remotes.is_empty() {
            return false;
        }
        let mut asked = vec!["info", "--show-origin"];
        asked.extend(["--user", "--system"].iter().filter(|o| request.has(o)));
        asked.push(request.app.as_str());
        let origin = tools.output(Tool::Flatpak, &asked).unwrap_or_default();
        remotes.contains(&origin.trim())
    }

    /// The remotes in an installation's settings that are marked so.
    fn unlisted(config: &str) -> Vec<&str> {
        let mut remote = None;
        let mut unlisted = Vec::new();
        for line in config.lines().map(str::trim) {
            if line.starts_with('[') {
                let name = line.strip_prefix("[remote \"");
                remote = name.and_then(|name| name.strip_suffix("\"]"));
            } else if line.replace(' ', "") == "xa.noenumerate=true" {
                unlisted.extend(remote);
            }
        }
        unlisted
    }
}

/// Where downloaded files are.
struct Places {
    downloads: PathBuf,
    /// The data of all apps, where a mail app keeps what came with a mail.
    apps: PathBuf,
    own: PathBuf,
}

impl Places {
    fn of(person: &Person, request: &Request) -> Self {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|config| config.is_absolute())
            .unwrap_or_else(|| person.home.join(".config"));
        let dirs = std::fs::read_to_string(config.join("user-dirs.dirs"));
        let own = person.data(&request.app);
        let real = |path: PathBuf| path.canonicalize().unwrap_or(path);
        Self {
            downloads: real(Self::downloads(&person.home, &dirs.unwrap_or_default())),
            apps: real(person.home.join(".var/app")),
            own: real(own),
        }
    }

    /// The folder `user-dirs.dirs` names. It may name the home folder, for a
    /// person who wants no such folder, and all files are not downloads then.
    fn downloads(home: &Path, dirs: &str) -> PathBuf {
        let named = dirs.lines().find_map(|line| {
            let value = line.trim().strip_prefix("XDG_DOWNLOAD_DIR=")?;
            let value = value.trim_matches('"');
            Some(match value.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(value),
            })
        });
        named
            .filter(|folder| folder.is_absolute() && !home.starts_with(folder))
            .unwrap_or_else(|| home.join("Downloads"))
    }

    /// Whether `file` is one that was downloaded: by where it is, or by the
    /// address that the program which downloaded it wrote down with it.
    fn downloaded(&self, file: &Path) -> bool {
        let Ok(file) = file.canonicalize() else {
            return false;
        };
        let elsewhere = file.starts_with(&self.apps) && !file.starts_with(&self.own);
        file.is_file() && (file.starts_with(&self.downloads) || elsewhere || Self::marked(&file))
    }

    fn marked(file: &Path) -> bool {
        rustix::fs::getxattr(file, c"user.xdg.origin.url", &mut [0_u8; 0]).is_ok()
    }
}

#[cfg(test)]
mod tests;
