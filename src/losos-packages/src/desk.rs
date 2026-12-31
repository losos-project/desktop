//! One package, from the request until it is open in its system.

use std::{
    collections::HashSet,
    fs::File,
    sync::{Mutex, PoisonError},
};

use losos_asking::{AppId, Asker, Installations, Question};
use tracing::info;
use zbus::blocking::Connection;

use losos_package_kinds::{Holds, Kind, System};

use crate::{
    archive::Archive,
    beside::Beside,
    find::Find,
    name::Name,
    notice::Notice,
    origin::Origin,
    problem::Problem,
    stage::{Copy, Stage},
    status::State,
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
        self.told(&name, self.steps(wish, is_over))
    }

    /// Installs a package that the person has already said yes to.
    pub fn install(&self, package: &File) -> Result<System, Problem> {
        let name = Name::of(package);
        let done = Find::of(package, &Origin::Person).and_then(|find| self.hand_over(&find));
        self.told(&name, done)
    }

    fn told(&self, name: &Name, done: Result<System, Problem>) -> Result<System, Problem> {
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

    fn steps(&self, wish: &Wish, is_over: &dyn Fn() -> bool) -> Result<System, Problem> {
        let find = Find::of(&wish.package, &wish.origin)?;
        let question = Self::question(&find).over(&wish.window);
        if !self.ask(&wish.origin, question, is_over)? {
            return Err(Problem::Refused);
        }
        self.hand_over(&find)
    }

    /// From here on it is the person who wants it, whatever becomes of the
    /// program that asked and of its file.
    fn hand_over(&self, find: &Find) -> Result<System, Problem> {
        let (guest, name) = (find.guest(), find.name());
        let system = guest.system();
        let copy = match find.beside() {
            Beside::Nothing => Some(self.copy(find)?),
            _ => None,
        };
        if find.state() != State::Running {
            let title = format!("{} is starting", system.name());
            let text = format!("“{}” opens as soon as it is ready.", name.as_str());
            Notice::new(&title, &text).show(&self.bus);
        }
        guest.ready()?;
        match (find.beside(), copy) {
            (Beside::Shared(program), _) => guest.start(program)?,
            (Beside::Folder { folder, program }, _) => {
                guest.start(&format!("{}\\{program}", guest.put(folder)?))?;
            }
            (Beside::Nothing, Some((kind, copy))) => guest.open(kind, copy.path())?,
            (Beside::Nothing, None) => return Err(Problem::Changed),
        }
        if system.lists_apps() {
            let title = format!("“{}” is installed", name.as_str());
            Notice::new(&title, "It is in the app grid.").show(&self.bus);
        }
        Ok(system)
    }

    /// The package that the guest gets, and what it is: the file itself, or
    /// the one in it that the guest cannot take out.
    fn copy(&self, find: &Find) -> Result<(Kind, Copy), Problem> {
        let (kind, name) = (find.kind(), find.name());
        let copy = self.stage.copy(find.package(), &name.for_guest(kind))?;
        let whole = File::open(copy.path())?;
        if Archive::kind(&whole)? != kind {
            return Err(Problem::Changed);
        }
        // Windows opens the whole by itself, as its installers want all of it.
        let holds = match kind {
            Kind::Disc(holds) | Kind::Archive(holds) if kind.system() != Some(System::Windows) => {
                holds
            }
            _ => return Ok((kind, copy)),
        };
        let inner = self.stage.unpack(&whole, holds)?;
        let package = Kind::of(&File::open(inner.path())?)?;
        if package.system() == kind.system() {
            let ending = Name::of(&File::open(inner.path())?).for_guest(package);
            return Ok((package, inner.called(&ending)?));
        }
        // An app of macOS is a folder, which is no file to take out.
        if holds == Holds::For(System::Macos) {
            return Ok((kind, copy));
        }
        Err(Problem::Unsupported(package))
    }

    fn question(find: &Find) -> Question {
        let system = find.guest().system();
        let mut text = format!("It is {}. {}", find.words(), system.reach());
        if let Some(setup) = find.setup() {
            text = format!("{text}\n\n{setup}");
        }
        let yes = if system.installs() { "Install" } else { "Open" };
        Question::new(system.question(find.name().as_str()), text)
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
