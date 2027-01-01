//! Router: which app, in which system, opens a file, and handing it over.

use std::{
    ffi::OsStr,
    fs,
    path::Path,
    process::{Command, Stdio},
};

use losos_words::t;

use crate::{
    carry::{Carry, Put},
    choice::Choices,
    entry::{Entries, Entry},
    exec::Exec,
    mount::Mount,
    places::Places,
    system::System,
    types::Types,
};

/// What it knows when it is asked.
#[derive(Debug)]
pub struct Router {
    places: Places,
    types: Types,
    entries: Entries,
    choices: Choices,
}

impl Router {
    pub fn new(places: Places) -> Self {
        Self {
            types: Types::known(&places),
            entries: Entries::installed(&places),
            choices: Choices::made(&places),
            places,
        }
    }

    /// The file's media type, and the apps that open it, best first.
    pub fn apps(&self, file: &Path) -> Result<(String, Vec<&Entry>), String> {
        let kind = self.types.of(file)?;
        let apps = self.choices.apps(&kind, &self.types, &self.entries);
        Ok((kind, apps))
    }

    /// Opens `file` with the app `with`, or with the best one. With `always`
    /// that app opens such files from now on.
    pub fn open(&self, file: &str, with: Option<&str>, always: bool) -> Result<(), String> {
        let path = Exec::path(file).ok_or_else(|| t!("%{file} is no file", file))?;
        let path = fs::canonicalize(&path).map_err(|why| format!("{path}: {why}"))?;
        let (kind, apps) = self.apps(&path)?;
        let app = match with {
            Some(id) => {
                let app = self.entries.find(id);
                app.ok_or_else(|| t!("there is no app %{id}", id))?
            }
            None => apps.first().ok_or_else(|| {
                let name = path.file_name().unwrap_or_default();
                t!(
                    "No app opens “%{name}”. The Store may have one.",
                    name = name.display()
                )
            })?,
        };
        if always {
            self.choose(&kind, app.id())?;
        }
        self.start(app, &path)
    }

    pub fn choose(&self, kind: &str, id: &str) -> Result<(), String> {
        let app = self.entries.find(id);
        let app = app.ok_or_else(|| t!("there is no app %{id}", id))?;
        let kind = self.types.main_name(kind);
        let chosen = Choices::choose(&self.places, kind, app.id());
        chosen.map_err(|why| format!("keeping the choice: {why}"))
    }

    /// Starts an app in a unit of its own, as whatever asked may be gone
    /// before the app is.
    fn start(&self, app: &Entry, file: &Path) -> Result<(), String> {
        let exec = Exec::with(app.exec(), file);
        let exec = exec.ok_or_else(|| t!("%{name} cannot be started", name = app.name()))?;
        let ran = Command::new("systemd-run")
            .args(["--user", "--quiet", "--collect", "--slice=app.slice"])
            .arg(format!(
                "--working-directory={}",
                self.places.home().display()
            ))
            .arg("--")
            .args(exec.words())
            .stdin(Stdio::null())
            .output()
            .map_err(|why| format!("systemd-run: {why}"))?;
        if ran.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&ran.stderr);
        Err(t!(
            "%{name} did not start: %{why}",
            name = app.name(),
            why = why.trim()
        ))
    }

    /// Opens an app of a system, with a file of this PC's if there is one,
    /// and brings the file back when it is saved there.
    pub fn open_in(system: System, id: &str, file: Option<&str>) -> Result<(), String> {
        let places = Places::here();
        let open = |file: Option<&OsStr>| {
            let mut command = Command::new(system.command());
            command.args(["open", id]).args(file).stdin(Stdio::null());
            command
        };
        let Some(file) = file else {
            return Self::finish(&mut open(None), system);
        };
        let path = Exec::path(file).ok_or_else(|| t!("%{file} is no file", file))?;
        let path = fs::canonicalize(&path).map_err(|why| format!("{path}: {why}"))?;
        if let Some(there) = Self::seen_there(system, &path, &places) {
            return Self::finish(&mut open(Some(there.as_ref())), system);
        }
        let mount = Mount::of(system, &places);
        let named = |there: &Path| {
            let named = mount.path_there(there);
            named.ok_or_else(|| {
                t!(
                    "%{path} is no name in %{system}",
                    path = there.display(),
                    system = system.name()
                )
            })
        };
        match Carry::put(&path, system, &places)? {
            Put::There(there) => Self::finish(&mut open(Some(named(&there)?.as_ref())), system),
            Put::Carried(carry) => {
                let there = named(carry.there())?;
                let app = open(Some(there.as_ref())).spawn();
                let app = app.map_err(|why| format!("{}: {why}", system.name()))?;
                carry.keep(app)
            }
        }
    }

    /// What the system calls a file that it sees by itself: one of its own,
    /// or one in a home that it has as well.
    fn seen_there(system: System, path: &Path, places: &Places) -> Option<String> {
        if let Some(own) = Mount::of(system, places).path_there(path) {
            return Some(own);
        }
        let home = system.home_there()?;
        let inner = path.strip_prefix(places.home()).ok()?.to_str()?;
        // Windows sees such a name as another one.
        let is_plain = !inner.contains(['<', '>', ':', '"', '\\', '|', '?', '*']);
        is_plain.then(|| format!("{home}\\{}", inner.replace('/', "\\")))
    }

    fn finish(command: &mut Command, system: System) -> Result<(), String> {
        let ended = command.status();
        let ended = ended.map_err(|why| format!("{}: {why}", system.name()))?;
        if ended.success() {
            return Ok(());
        }
        Err(t!("%{name} did not open the app", name = system.name()))
    }
}
