//! `serve`: the container while anything runs in it, and the commands that
//! come out of it.

use std::os::unix::net::{UnixDatagram, UnixListener, UnixStream};
use std::process::{Child, ExitCode, Stdio};
use std::sync::Arc;
use std::thread;

use losos_asking::Asker;
use losos_words::t;
use miette::{Context, IntoDiagnostic, Result};
use zbus::blocking::Connection;

use crate::config::Config;
use crate::container::Container;
use crate::files::Files;
use crate::home::Home;
use crate::links::Links;
use crate::person::Person;
use crate::place::Folder;
use crate::request::{Reply, Request, Wire};
use crate::rules::Verdict;
use crate::settings::Settings;
use crate::tool::Tool;
use crate::visitors::Visitors;

mod question;
mod waits;

use question::Asked;
use waits::Waits;

#[derive(Clone, Debug)]
pub struct Host {
    config: Arc<Config>,
    person: Person,
    home: Home,
}

impl Host {
    pub fn new(config: Config) -> Result<Self> {
        let person = Person::new()?;
        Ok(Self {
            home: Home::new(person.home(), config.shared()),
            config: Arc::new(config),
            person,
        })
    }

    /// Until nothing runs in the container any more.
    pub fn serve(&self) -> Result<ExitCode> {
        let folder = Folder::of(&self.person);
        let _ = std::fs::remove_dir_all(folder.path());
        std::fs::create_dir_all(folder.path()).into_diagnostic()?;
        self.home.prepare()?;
        Settings::new(&self.home, self.config.settings()).bring();
        let mut windows = Self::windows(&folder)?;
        let door = UnixListener::bind(folder.door()).into_diagnostic()?;
        let mut container = Container::start(&self.person, &folder)?;
        Links::keep(self.home.clone());
        let host = self.clone();
        thread::spawn(move || host.take(&door));
        let visitors = Visitors::default();
        visitors.serve(&folder, container.way())?;
        Self::say_ready();
        while container.idle().is_ok() {
            if visitors.close() {
                break;
            }
        }
        drop(container);
        if let Some(windows) = &mut windows {
            let _ = windows.kill();
            let _ = windows.wait();
        }
        std::fs::remove_dir_all(folder.path()).into_diagnostic()?;
        Ok(ExitCode::SUCCESS)
    }

    /// `waypipe` turns what programs in the container draw into windows. The
    /// compositor knows them as a sandboxed app's, and keeps from them what
    /// it keeps from any such app.
    fn windows(folder: &Folder) -> Result<Option<Child>> {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return Ok(None);
        }
        let mut waypipe = Tool::Waypipe
            .companion()?
            .args(["--no-gpu", "--secctx", "org.losos.Terminal", "--socket"])
            .arg(folder.windows())
            .arg("client")
            .stdin(Stdio::null())
            .spawn()
            .into_diagnostic()
            .wrap_err("starting waypipe")?;
        for _ in 0..1000 {
            if folder.windows().exists() {
                return Ok(Some(waypipe));
            }
            if waypipe.try_wait().into_diagnostic()?.is_some() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
        tracing::warn!("programs in the terminal have no windows");
        Ok(None)
    }

    /// Tells systemd that windows may come in.
    fn say_ready() {
        let Some(socket) = std::env::var_os("NOTIFY_SOCKET") else {
            return;
        };
        let told = UnixDatagram::unbound().and_then(|to| to.send_to(b"READY=1", socket));
        if let Err(error) = told {
            tracing::warn!(%error, "systemd was not told");
        }
    }

    fn take(&self, door: &UnixListener) {
        for caller in door.incoming().flatten() {
            let host = self.clone();
            thread::spawn(move || {
                let reply = host.answer(&caller).unwrap_or_else(|error| {
                    tracing::warn!(%error, "a command from the terminal");
                    Reply::Refused(error.to_string())
                });
                let _ = Wire::write(&caller, &reply);
            });
        }
    }

    fn answer(&self, caller: &UnixStream) -> Result<Reply> {
        let files = Files::receive(caller).into_diagnostic()?;
        let request: Request = Wire::read(caller)?;
        let program = self.config.programs().get(request.name());
        let verdict = program.map_or(Verdict::Refused, |p| p.verdict(request.words()));
        let (Some(program), Verdict::Runs | Verdict::Asks) = (program, verdict) else {
            let why = t!(
                "this does not run from the terminal's container. Ctrl+Alt+F3 has a \
                 shell outside of it"
            );
            return Ok(Reply::Refused(why.to_owned()));
        };
        let waits = Waits::of(caller)?;
        if verdict == Verdict::Asks && !self.ask(&request, &waits)? {
            return Ok(Reply::Refused(t!("you did not allow it").to_owned()));
        }
        tracing::info!(command = %Asked::new(&request), "runs for the terminal");
        let folder = self.home.outside(request.folder());
        let folder = folder.filter(|folder| folder.is_dir());
        let folder = folder.unwrap_or_else(|| self.person.home().to_owned());
        waits.run(program.path(), &folder, &request, files)
    }

    fn ask(&self, request: &Request, waits: &Waits) -> Result<bool> {
        let question = Asked::new(request).question()?;
        let bus = Connection::session().into_diagnostic()?;
        let asker = Asker::new(bus, self.config.backend().to_owned(), "losos_terminal");
        Ok(asker.ask(&question, &|| waits.over()) == Some(true))
    }
}
