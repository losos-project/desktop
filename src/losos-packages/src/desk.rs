//! One package, from the request until it is open in its system.

use std::{
    collections::HashSet,
    fs::File,
    sync::{Mutex, PoisonError},
};

use losos_asking::{AppId, Asker, Installations, Question};
use tracing::info;
use zbus::blocking::Connection;

use crate::{
    guest::Guest, kind::Kind, name::Name, notice::Notice, origin::Origin, problem::Problem,
    stage::Stage, status::State, system::System,
};

/// Where every request is dealt with.
#[derive(Debug)]
pub struct Desk {
    bus: Connection,
    asker: Asker,
    installed: Installations,
    stage: Stage,
    /// The apps that have a question open. An app has one at a time.
    asking: Mutex<HashSet<AppId>>,
}

/// What a program asks for.
#[derive(Debug)]
pub struct Wish {
    package: File,
    origin: Origin,
    /// The window of the program's, for the dialog to belong to.
    window: String,
}

impl Wish {
    pub const fn new(package: File, origin: Origin, window: String) -> Self {
        Self {
            package,
            origin,
            window,
        }
    }
}

impl Desk {
    pub fn new(bus: Connection, backend: String, installed: Installations, stage: Stage) -> Self {
        Self {
            asker: Asker::new(bus.clone(), backend, "losos_packages"),
            bus,
            installed,
            stage,
            asking: Mutex::default(),
        }
    }

    /// Opens the package, or tells the person why not. `is_over` says whether
    /// the program that asked has gone or changed its mind.
    pub fn open(&self, wish: &Wish, is_over: &dyn Fn() -> bool) -> Result<System, Problem> {
        let name = Name::of(&wish.package);
        let done = self.steps(wish, &name, is_over);
        match &done {
            Ok(system) => info!(system = system.name(), "opened a package"),
            Err(why) => {
                info!(%why, "did not open a package");
                if why.is_news() {
                    let title = format!("“{}” did not open", name.as_str());
                    Notice::new(&title, &why.to_string())
                        .until_closed()
                        .show(&self.bus);
                }
            }
        }
        done
    }

    fn steps(
        &self,
        wish: &Wish,
        name: &Name,
        is_over: &dyn Fn() -> bool,
    ) -> Result<System, Problem> {
        if !wish.package.metadata()?.is_file() {
            return Err(Problem::NotAFile);
        }
        let kind = Kind::of(&wish.package)?;
        let guest = Guest::of(kind).ok_or(Problem::Unsupported(kind))?;
        let system = guest.system();
        let state = guest.status()?.state();
        let question = Self::question(system, kind, state, name).over(&wish.window);
        if !self.ask(&wish.origin, question, is_over)? {
            return Err(Problem::Refused);
        }
        // From here on it is the person who wants it, whatever becomes of
        // the program that asked and of its file.
        let copy = self.stage.copy(&wish.package, &name.for_guest(kind))?;
        if Kind::of(&File::open(copy.path())?)? != kind {
            return Err(Problem::Changed);
        }
        if state != State::Running {
            let title = format!("{} is starting", system.name());
            let text = format!("“{}” opens as soon as it is ready.", name.as_str());
            Notice::new(&title, &text).show(&self.bus);
        }
        guest.ready()?;
        guest.open(kind, copy.path())?;
        if system == System::Flatpak {
            let title = format!("“{}” is installed", name.as_str());
            Notice::new(&title, "It is in the app grid.").show(&self.bus);
        }
        Ok(system)
    }

    fn question(system: System, kind: Kind, state: State, name: &Name) -> Question {
        let mut text = format!("It is {}. {}", kind.words(), system.reach());
        if matches!(state, State::New | State::Failed) {
            text = format!("{text}\n\n{}", system.setup());
        }
        let yes = if system.installs() { "Install" } else { "Open" };
        Question::new(system.question(name.as_str()), text)
            .with_buttons(yes, "Cancel")
            .with_icon("system-software-install")
    }

    fn ask(
        &self,
        origin: &Origin,
        question: Question,
        is_over: &dyn Fn() -> bool,
    ) -> Result<bool, Problem> {
        let question = origin.sign(question, &self.installed);
        let Origin::App(app) = origin else {
            return Ok(self.asker.ask(&question, is_over) == Some(true));
        };
        let asking = || self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        if !asking().insert(app.clone()) {
            return Err(Problem::Busy);
        }
        let answer = self.asker.ask(&question, is_over);
        asking().remove(app);
        Ok(answer == Some(true))
    }
}
