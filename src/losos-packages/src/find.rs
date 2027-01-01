//! What a file turned out to be, before anybody is asked about it.

use std::{env, fs, fs::File, path::Path};

use losos_asking::Question;
use losos_package_kinds::Kind;
use losos_words::t;
use serde::Serialize;

use crate::{
    archive::Archive, beside::Beside, guest::Guest, name::Name, origin::Origin, problem::Problem,
    status::State,
};

/// A package and the system for it.
#[derive(Debug)]
pub struct Find<'a> {
    package: &'a File,
    name: Name,
    kind: Kind,
    guest: Guest,
    state: State,
    beside: Beside,
}

/// The same for the Store, as `losos-packages about` prints it.
#[derive(Debug, Serialize)]
pub struct About<'a> {
    name: &'a str,
    /// What it is, as in "It is a Windows installer".
    what: &'a str,
    system: &'a str,
    /// What it can do once it is open.
    reach: &'a str,
    /// What it takes to have the system, for a person who does not.
    setup: Option<&'a str>,
    /// Whether it is installed there, and not only opened.
    installs: bool,
}

impl<'a> Find<'a> {
    pub fn of(package: &'a File, origin: &Origin) -> Result<Self, Problem> {
        if !package.metadata()?.is_file() {
            return Err(Problem::NotAFile);
        }
        let kind = Archive::kind(package)?;
        let guest = Guest::of(kind).ok_or(Problem::Unsupported(kind))?;
        let state = guest.status()?.state();
        // An app says nothing of where its file is, and could change what is
        // beside it after the person said yes.
        let beside = match (kind, origin) {
            (Kind::Exe | Kind::Msi, Origin::Person) => Self::around(package),
            _ => Beside::Nothing,
        };
        Ok(Self {
            name: Name::of(package),
            package,
            kind,
            guest,
            state,
            beside,
        })
    }

    fn around(package: &File) -> Beside {
        let home = env::var_os("HOME").unwrap_or_default();
        let mounts = fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        let path = Name::path(package);
        path.map_or(Beside::Nothing, |path| {
            Beside::of(&path, Path::new(&home), &mounts)
        })
    }

    pub const fn package(&self) -> &File {
        self.package
    }

    pub const fn name(&self) -> &Name {
        &self.name
    }

    pub const fn kind(&self) -> Kind {
        self.kind
    }

    pub const fn guest(&self) -> Guest {
        self.guest
    }

    pub const fn state(&self) -> State {
        self.state
    }

    pub const fn beside(&self) -> &Beside {
        &self.beside
    }

    /// What it is, and whether more than the file goes to the guest.
    pub fn words(&self) -> &'static str {
        match self.beside {
            Beside::Folder { .. } => {
                t!("a Windows program, which opens with all that is beside it")
            }
            _ => self.kind.words(),
        }
    }

    pub fn setup(&self) -> Option<&'static str> {
        let is_missing = matches!(self.state, State::New | State::Failed);
        is_missing.then(|| self.guest.system().setup())
    }

    /// What the person is asked before it opens.
    pub fn question(&self) -> Question {
        let system = self.guest.system();
        let mut text = t!("It is %{kind}.", kind = self.words());
        text = format!("{text} {}", system.reach());
        if let Some(setup) = self.setup() {
            text = format!("{text}\n\n{setup}");
        }
        let yes = if system.installs() {
            t!("Install")
        } else {
            t!("Open")
        };
        Question::new(system.question(self.name.as_str()), text)
            .with_buttons(yes, t!("Cancel"))
            .with_icon("system-software-install")
    }

    pub fn about(&self) -> About<'_> {
        let system = self.guest.system();
        About {
            name: self.name.as_str(),
            what: self.words(),
            system: system.name(),
            reach: system.reach(),
            setup: self.setup(),
            installs: system.installs(),
        }
    }
}
