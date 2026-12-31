//! Whether the preloaded allocator breaks an app, from the app's facts.

use std::{collections::BTreeMap, fs, path::Path};

use miette::{IntoDiagnostic as _, Result, WrapErr as _, miette};

use crate::{
    app::App,
    elf::{Elf, Kind},
    function::{Function, Origin},
    verdict::{Problem, Unprotected, Verdict},
};

/// The library the runtime preloads.
pub struct Preload {
    provides: Vec<Function>,
    versions: Vec<String>,
}

impl Preload {
    /// Reads the library.
    pub fn read(path: &Path) -> Result<Self> {
        let data = fs::read(path)
            .into_diagnostic()
            .wrap_err_with(|| format!("reading {}", path.display()))?;
        let elf = Elf::read("preload", &data)
            .filter(|elf| !elf.provides().is_empty())
            .ok_or_else(|| miette!("{} is no allocator", path.display()))?;
        Ok(Self {
            provides: elf.provides().to_vec(),
            versions: Elf::versions(&data).into_diagnostic()?,
        })
    }

    /// Judges one app.
    pub fn judge(&self, app: &App) -> Verdict {
        let mut problems = Vec::new();
        let libraries: BTreeMap<&str, &Elf> = app
            .files()
            .iter()
            .filter_map(|elf| Some((elf.soname()?, elf)))
            .collect();
        for elf in app.files() {
            if elf.is_libc() {
                problems.extend(self.old_libc(elf));
            } else if elf.kind() == Kind::Program {
                problems.extend(self.takes_over(elf, app));
                problems.extend(self.mixes(elf, &libraries));
            }
        }
        let mut unprotected: Vec<_> = app.files().iter().filter_map(Unprotected::of).collect();
        if app.preloads() {
            unprotected.push(Unprotected::PreloadsItself);
        }
        problems.sort();
        problems.dedup();
        unprotected.sort_unstable();
        unprotected.dedup();
        Verdict::new(app, problems, unprotected)
    }

    /// A program's own functions come before the preloaded ones. Those it
    /// lacks came from libstdc++, which calls the program's; now they come
    /// from the preload, whose checks and rounding are not libstdc++'s.
    fn takes_over(&self, program: &Elf, app: &App) -> Vec<Problem> {
        if !Self::allocates(program) {
            return Vec::new();
        }
        self.provides
            .iter()
            .filter(|function| !program.provides().contains(function))
            .filter(|function| match function.origin() {
                // The C library's own, which no more fitted the program's.
                Origin::Libc => false,
                Origin::Cxx => true,
                Origin::Allocator => app
                    .files()
                    .iter()
                    .any(|elf| elf.imports().contains(function)),
            })
            .map(|function| Problem::TakesOver {
                program: program.path().to_owned(),
                function: function.name().to_owned(),
            })
            .collect()
    }

    /// Follows each function a linked library gives out memory with to
    /// whoever takes that memory back, before and after the preload.
    fn mixes(&self, program: &Elf, libraries: &BTreeMap<&str, &Elf>) -> Vec<Problem> {
        let linked = Self::linked(program, libraries);
        let mut problems = Vec::new();
        for library in linked.iter().filter(|elf| Self::allocates(elf)) {
            for function in library.provides() {
                let backs = function.counterparts();
                let parted = |back| {
                    let same = |preloaded| {
                        self.owner(function, program, &linked, preloaded)
                            == self.owner(back, program, &linked, preloaded)
                    };
                    same(false) && !same(true)
                };
                if backs.iter().any(parted) {
                    problems.push(Problem::Mixes {
                        library: library.path().to_owned(),
                        function: function.name().to_owned(),
                    });
                }
            }
        }
        problems
    }

    /// The file whose heap a function works on; none for the C library's.
    /// A program's own operators have no heap where it has no `malloc`.
    fn owner<'a>(
        &self,
        function: &Function,
        program: &'a Elf,
        linked: &[&'a Elf],
        preloaded: bool,
    ) -> Option<&'a str> {
        if program.provides().contains(function) {
            return if function.origin() == Origin::Cxx && !Self::allocates(program) {
                self.owner(&function.underlying(), program, linked, preloaded)
            } else {
                Some(program.path())
            };
        }
        if preloaded && self.provides.contains(function) {
            return Some("preload");
        }
        if let Some(library) = linked.iter().find(|elf| elf.provides().contains(function)) {
            return Some(library.path());
        }
        (function.origin() == Origin::Cxx)
            .then(|| self.owner(&function.underlying(), program, linked, preloaded))?
    }

    /// The app's libraries a program loads at its start.
    fn linked<'a>(program: &Elf, libraries: &BTreeMap<&str, &'a Elf>) -> Vec<&'a Elf> {
        let mut found: Vec<&Elf> = Vec::new();
        let mut names: Vec<&str> = program.needed().iter().map(String::as_str).collect();
        while let Some(name) = names.pop() {
            if let Some(elf) = libraries.get(name).copied()
                && !found.iter().any(|known| known.path() == elf.path())
            {
                names.extend(elf.needed().iter().map(String::as_str));
                found.push(elf);
            }
        }
        found
    }

    fn old_libc(&self, libc: &Elf) -> Option<Problem> {
        let lacks = self
            .versions
            .iter()
            .find(|version| !libc.defines(version))?;
        Some(Problem::OldLibc {
            library: libc.path().to_owned(),
            lacks: lacks.clone(),
        })
    }

    /// Whether a file is an allocator, and not a plug-in that only has
    /// operators of its own.
    pub fn allocates(elf: &Elf) -> bool {
        elf.provides()
            .iter()
            .any(|function| function.name() == "malloc")
    }
}

#[cfg(test)]
mod tests;
