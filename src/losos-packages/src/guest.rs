//! Getting a system up, and handing it the package.

use std::{
    ffi::OsStr,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use losos_package_kinds::{Kind, System};
use losos_words::t;

use crate::{
    problem::Problem,
    status::{State, Status},
};

/// A person's own copy of a system.
#[derive(Clone, Copy, Debug)]
pub struct Guest(System);

impl Guest {
    /// How long until it is asked again how it is.
    const fn pause() -> Duration {
        Duration::from_secs(2)
    }

    /// How often it may be found not to have begun what it was told.
    const fn patience() -> u32 {
        10
    }

    /// The one that opens `kind`. An app for Apple's devices goes to iOS,
    /// unless iPadOS is the one the person has.
    pub fn of(kind: Kind) -> Option<Self> {
        let is_there = |system| {
            let status = Self(system).status();
            status.is_ok_and(|status| status.state() != State::New)
        };
        Some(Self(match kind.system()? {
            System::Ios if !is_there(System::Ios) && is_there(System::Ipados) => System::Ipados,
            system => system,
        }))
    }

    pub const fn system(self) -> System {
        self.0
    }

    /// How it is, unless it can't open anything on this computer.
    pub fn status(self) -> Result<Status, Problem> {
        if self.0 == System::Flatpak {
            return Ok(Status::running());
        }
        let name = self.0.name();
        let missing = || Problem::CannotRun(t!("%{name} app support does not answer.", name));
        let said = Command::new(self.0.command())
            .arg("status")
            .stdin(Stdio::null())
            .output()
            .map_err(|_| missing())?;
        let status = Status::parse(&said.stdout).ok_or_else(missing)?;
        match status.state() {
            State::Unsupported => Err(Problem::CannotRun(status.detail())),
            _ if status.is_pure_darwin() => Err(Problem::PureDarwin),
            _ => Ok(status),
        }
    }

    /// Sets it up if need be and starts it, and waits until it is up: for as
    /// long as a setup takes, which can be hours.
    pub fn ready(self) -> Result<(), Problem> {
        let (mut idle, mut is_told, mut has_begun) = (0, false, false);
        loop {
            let status = self.status()?;
            match status.state() {
                State::Running => return Ok(()),
                // Before it has begun, that is still the last time's.
                State::Failed if has_begun || idle == Self::patience() => {
                    return Err(self.not_set_up(status.detail()));
                }
                State::New | State::Failed if !is_told => {
                    self.set_up()?;
                    is_told = true;
                }
                State::Off if idle < Self::patience() => {
                    self.tell(&["start".as_ref()])?;
                    idle += 1;
                }
                State::New | State::Failed if idle < Self::patience() => idle += 1,
                State::New | State::Failed | State::Off => {
                    return Err(self.not_set_up(t!("it did not start.").to_owned()));
                }
                _ => has_begun = true,
            }
            thread::sleep(Self::pause());
        }
    }

    fn not_set_up(self, why: String) -> Problem {
        Problem::NotSetUp {
            system: self.0,
            why,
        }
    }

    /// Starts the setup, which goes on by itself.
    fn set_up(self) -> Result<(), Problem> {
        if self.0 != System::Android {
            return self.tell(&["setup".as_ref()]);
        }
        // There `setup` is the setup itself, which its unit runs.
        let unit = "android-app-support-setup.service";
        let start = ["--user", "--no-block", "start", unit].map(OsStr::new);
        self.run("systemctl", &start).map(drop)
    }

    /// Hands it the package, and shows the windows of what opens there.
    pub fn open(self, kind: Kind, package: &Path) -> Result<(), Problem> {
        let package = package.as_os_str();
        let install = ["install", "--user", "--noninteractive"].map(OsStr::new);
        match self.0 {
            System::Android => {
                return self.tell(&["install".as_ref(), "--open".as_ref(), package]);
            }
            System::Flatpak => {
                let from = match kind {
                    Kind::Flatpak => "--bundle",
                    _ => "--from",
                };
                let words = install.into_iter().chain([from.as_ref(), package]);
                return self.tell(&words.collect::<Vec<_>>());
            }
            System::Ubuntu | System::Fedora => {
                return self.tell(&["install".as_ref(), package]);
            }
            System::Windows | System::Macos => self.tell(&["send".as_ref(), package])?,
            System::Ios | System::Ipados | System::Tvos => {
                self.tell(&["install".as_ref(), package])?;
            }
        }
        self.show()
    }

    /// Copies a folder into it, and gives the path there.
    pub fn put(self, folder: &Path) -> Result<String, Problem> {
        let key = self.0.command().trim_end_matches("-app-support");
        let words = ["put".as_ref(), key.as_ref(), folder.as_os_str()];
        let said = self.run("losos-router", &words)?;
        Ok(said.trim_end_matches('\n').to_owned())
    }

    /// Starts a program that it has or sees, and shows its windows.
    pub fn start(self, program: &str) -> Result<(), Problem> {
        self.tell(&["open-file".as_ref(), program.as_ref()])?;
        self.show()
    }

    /// Has its windows shown here for as long as there are any. One that is
    /// shown already says so and ends.
    fn show(self) -> Result<(), Problem> {
        let verb = match self.0 {
            System::Ios | System::Ipados | System::Tvos => "screen",
            _ => "show",
        };
        let apart = ["--user", "--quiet", "--collect", "--slice=app.slice", "--"];
        let words = apart.into_iter().chain([self.0.command(), verb]);
        let words = words.map(OsStr::new).collect::<Vec<_>>();
        self.run("systemd-run", &words).map(drop)
    }

    fn tell(self, words: &[&OsStr]) -> Result<(), Problem> {
        self.run(self.0.command(), words).map(drop)
    }

    /// Runs it to its end, and gives what it said.
    fn run(self, program: &str, words: &[&OsStr]) -> Result<String, Problem> {
        let guest = |why: String| Problem::Guest {
            system: self.0,
            why,
        };
        let ran = Command::new(program)
            .args(words)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| guest(format!("{program}: {e}")))?;
        if ran.status.success() {
            return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
        }
        // adb and the others end with the line that says why.
        let errors = String::from_utf8_lossy(&ran.stderr);
        let last = errors.lines().rfind(|line| !line.trim().is_empty());
        let own = format!("{program}: ");
        let why = last.map_or(t!("it did not say why"), |last| {
            last.trim_start_matches(&own)
        });
        Err(guest(why.to_owned()))
    }
}
