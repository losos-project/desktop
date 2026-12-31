//! A window's way into the container.

use std::io::{BufRead, BufReader, IsTerminal};
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, ExitCode};

use miette::{Context, IntoDiagnostic, Result, bail, miette};

use crate::config::Config;
use crate::inside::Inside;
use crate::person::Person;
use crate::place::{Folder, Place};
use crate::request::Request;
use crate::tool::Tool;
use crate::visitors::Way;

#[derive(Debug)]
pub struct Shell {
    person: Person,
    /// The person's, by its path.
    shell: String,
}

impl Shell {
    pub fn new() -> Result<Self> {
        let person = Person::new()?;
        let line = person.line()?;
        let shell = line.rsplit(':').next().unwrap_or("/bin/sh").to_owned();
        Ok(Self { person, shell })
    }

    /// Runs the person's shell with `words`, to its end.
    pub fn open(&self, words: &[String]) -> Result<ExitCode> {
        if Path::new(Place::Door.path()).exists() {
            // A terminal that was opened in the container.
            let error = Command::new(&self.shell).args(words).exec();
            return Err(error).into_diagnostic();
        }
        let (way, visit) = self.come_in()?;
        let (first, holder) = (way.first(), way.holder());
        let folder = std::env::current_dir().unwrap_or_else(|_| self.person.home().to_owned());
        let nsenter = Tool::Nsenter.path()?;
        let status = Command::new(&nsenter)
            .args(["--preserve-credentials", "--user", "--mount", "--net"])
            .args(["--ipc", "--uts", "--pid"])
            .arg(format!("--target={first}"))
            .arg("--")
            // As the person: the first program is root there.
            .arg(&nsenter)
            .arg("--preserve-credentials")
            .arg(format!("--user=/proc/{holder}/ns/user"))
            .arg("--")
            .arg(std::env::current_exe().into_diagnostic()?)
            .arg("enter")
            .args([&folder, Path::new(&self.shell)])
            .args(words)
            .env_clear()
            .envs(self.environment())
            .status()
            .into_diagnostic()
            .wrap_err("going into the container")?;
        drop(visit);
        let code = status.code().or(status.signal().map(|s| 128 + s));
        let code = code.and_then(|code| u8::try_from(code).ok());
        Ok(code.map_or(ExitCode::FAILURE, ExitCode::from))
    }

    /// The way into the container, and what keeps it from ending. Starts the container if there is none.
    fn come_in(&self) -> Result<(Way, UnixStream)> {
        let door = Folder::of(&self.person).visitors();
        let visit = || {
            let visit = UnixStream::connect(&door).ok()?;
            let mut line = String::new();
            BufReader::new(&visit).read_line(&mut line).ok()?;
            let (first, holder) = line.trim().split_once(' ')?;
            let (first, holder) = (first.parse().ok()?, holder.parse().ok()?);
            Some((Way::new(first, holder), visit))
        };
        if let Some(inside) = visit() {
            return Ok(inside);
        }
        // One that ends just now is waited for.
        for _ in 0..3 {
            let status = Tool::Systemctl
                .command()?
                .args(["--user", "start", "losos-terminal.service"])
                .status()
                .into_diagnostic()?;
            if !status.success() {
                bail!(
                    "the terminal's container did not start: journalctl --user -u losos-terminal"
                );
            }
            if let Some(inside) = visit() {
                return Ok(inside);
            }
        }
        Err(miette!("the terminal's container ends at once"))
    }

    /// What a shell needs to know. The rest may have keys in it.
    fn environment(&self) -> Vec<(String, String)> {
        let kept = |name: &str| {
            Request::looks(name)
                || matches!(
                    name,
                    "HOME" | "USER" | "LOGNAME" | "TERM_PROGRAM" | "TZ" | "TZDIR" | "EDITOR"
                )
                || matches!(name, "XDG_RUNTIME_DIR" | "XDG_DATA_DIRS" | "XDG_CONFIG_DIRS")
                || matches!(name, "LOCALE_ARCHIVE" | "TERMINFO_DIRS" | "XCURSOR_THEME")
                || name == Config::variable()
                // Else the shell sets PATH anew, without the commands below.
                || name == "__NIXOS_SET_ENVIRONMENT_DONE"
        };
        let mut environment: Vec<_> = std::env::vars().filter(|(name, _)| kept(name)).collect();
        let path = std::env::var("PATH").unwrap_or_default();
        environment.extend([
            ("PATH".into(), format!("{}:{path}", Place::Commands.path())),
            ("SHELL".into(), self.shell.clone()),
        ]);
        environment
    }

    /// `enter <folder> <shell> <words>`: the last step, inside.
    pub fn enter(words: &[String]) -> Result<ExitCode> {
        let [folder, shell, words @ ..] = words else {
            bail!("usage: losos-terminal enter <folder> <shell> <words>");
        };
        // It has no use for a program with rights of its own.
        rustix::thread::set_no_new_privs(true).into_diagnostic()?;
        let home = std::env::var("HOME").unwrap_or_default();
        if std::env::set_current_dir(folder).is_err() {
            std::env::set_current_dir(home).into_diagnostic()?;
        }
        let mut command = if words.is_empty() && std::io::stdin().is_terminal() {
            // A terminal of the container's own: programs look theirs up by
            // its name, which the computer's has not in here.
            let mut script = Tool::Script.command()?;
            script.args([
                "--quiet",
                "--return",
                "--command",
                "exec \"$SHELL\"",
                "/dev/null",
            ]);
            script
        } else {
            let mut plain = Command::new(shell);
            plain.args(words);
            plain
        };
        if Path::new(Place::Windows.path()).exists() {
            command.env("WAYLAND_DISPLAY", Inside::display());
        }
        Err(command.exec()).into_diagnostic()
    }
}
