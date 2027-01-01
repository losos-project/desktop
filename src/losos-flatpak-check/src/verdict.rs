//! What the check says of an app.

use serde::Serialize;

use crate::{
    app::App,
    elf::{Elf, Kind},
    engine::Engine,
    judge::Preload,
};

/// A reason an app would stop working.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case", tag = "problem")]
pub enum Problem {
    /// The program has an allocator of its own, and the preloaded one takes
    /// over a function that called it before.
    TakesOver { program: String, function: String },
    /// A library gives out memory the preloaded allocator would take back.
    Mixes { library: String, function: String },
    /// The app brings a C library too old for the preloaded one.
    OldLibc { library: String, lacks: String },
}

/// A reason the allocator does not protect one of an app's programs.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unprotected {
    /// It has an allocator of its own, as browsers do.
    OwnAllocator,
    /// It is linked statically, as Go's are.
    Static,
    /// It is a 32-bit program.
    Bits32,
    /// The app sets `LD_PRELOAD` itself.
    PreloadsItself,
    /// LosOS leaves the allocator out, for a fault of the app's own.
    Exception,
}

/// What the check says of one app.
#[derive(Clone, Debug, Serialize)]
pub struct Verdict {
    name: String,
    /// Where it is from. Empty for an app in a folder.
    remote: String,
    runtime: String,
    problems: Vec<Problem>,
    unprotected: Vec<Unprotected>,
    /// What it ships that makes machine code while it runs.
    engines: Vec<Engine>,
}

impl Verdict {
    /// What was found in an app.
    pub fn new(app: &App, problems: Vec<Problem>, unprotected: Vec<Unprotected>) -> Self {
        Self {
            name: app.name().to_owned(),
            remote: String::new(),
            runtime: app.runtime().to_owned(),
            problems,
            unprotected,
            engines: Engine::all(app),
        }
    }

    /// An app that LosOS opens without the allocator.
    pub fn left_out(app: &App) -> Self {
        Self::new(app, Vec::new(), vec![Unprotected::Exception])
    }

    /// The same, of an app from `remote`.
    pub fn from(self, remote: &str) -> Self {
        Self {
            remote: remote.to_owned(),
            ..self
        }
    }

    /// `app/<ID>/x86_64/<branch>`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The runtime the app needs.
    pub fn runtime(&self) -> &str {
        &self.runtime
    }

    /// Why it would stop working; none when it would not.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Why the allocator does not protect all of it.
    pub fn unprotected(&self) -> &[Unprotected] {
        &self.unprotected
    }
}

impl Unprotected {
    /// Why the allocator does not protect a program, if it does not.
    pub fn of(elf: &Elf) -> Option<Self> {
        match elf.kind() {
            Kind::Program if Preload::allocates(elf) => Some(Self::OwnAllocator),
            Kind::Static => Some(Self::Static),
            Kind::Bits32 => Some(Self::Bits32),
            Kind::Program | Kind::Library => None,
        }
    }

    /// The reason in the report's words.
    pub fn reason(self) -> &'static str {
        match self {
            Self::OwnAllocator => "has an allocator of its own",
            Self::Static => "has a statically linked program",
            Self::Bits32 => "has a 32-bit program",
            Self::PreloadsItself => "sets LD_PRELOAD itself",
            Self::Exception => "has an exception, for a fault of its own",
        }
    }
}

impl Problem {
    /// The problem in the report's words.
    pub fn reason(&self) -> String {
        match self {
            Self::TakesOver { program, function } => {
                format!("`{program}` has its own allocator, but gets `{function}` from the preload")
            }
            Self::Mixes { library, function } => {
                format!(
                    "`{library}` gives out memory with `{function}` that the preload takes back"
                )
            }
            Self::OldLibc { library, lacks } => {
                format!("`{library}` is a C library without `{lacks}`, so programs do not start")
            }
        }
    }
}
