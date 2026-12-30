//! Installing apps one after another to read their files.

use std::{
    fs,
    path::{Path, PathBuf},
};

use miette::{IntoDiagnostic as _, Result, WrapErr as _};

use crate::{
    app::App,
    catalogue::{Entry, Flatpak},
    plan::Part,
};

/// The folder of facts, one file for each app and remote.
pub struct Scan {
    facts: PathBuf,
}

impl Scan {
    /// Takes the folder, made when it is missing.
    pub fn new(facts: &Path) -> Result<Self> {
        fs::create_dir_all(facts)
            .into_diagnostic()
            .wrap_err_with(|| format!("making {}", facts.display()))?;
        Ok(Self {
            facts: facts.to_owned(),
        })
    }

    /// Reads every app of a part that changed since its facts were written.
    /// One that does not install has no facts, which the report says.
    pub fn run(&self, part: &Part) -> Result<()> {
        println!("{}: {} apps", part.name(), part.apps().len());
        for app in part.apps() {
            if self.known(app).is_some() {
                println!("  {} has not changed", app.name());
                continue;
            }
            match Self::read(app).or_else(|_| Self::read(app)) {
                Ok(facts) => {
                    let text = serde_json::to_vec(&facts).into_diagnostic()?;
                    fs::write(self.file(app), text).into_diagnostic()?;
                    println!("  {} read", app.name());
                }
                Err(error) => println!("::warning::{} was not read: {error}", app.name()),
            }
        }
        Ok(())
    }

    /// The facts of an app, unless they are of another version of it.
    pub fn known(&self, app: &Entry) -> Option<App> {
        let text = fs::read(self.file(app)).ok()?;
        let facts: App = serde_json::from_slice(&text).ok()?;
        facts.is_of(app.commit()).then_some(facts)
    }

    /// Installs the app, reads it, and takes it off again. Its runtime
    /// stays for the next app, and what the vendor's server adds to an app
    /// while it installs is read too.
    fn read(app: &Entry) -> Result<App> {
        let options = ["--system", "--noninteractive", "--assumeyes"];
        let install = [
            "install",
            "--no-related",
            "--or-update",
            app.remote(),
            app.name(),
        ];
        Flatpak::run(&[&install[..1], &options, &install[1..]].concat())?;
        let folder = Flatpak::run(&["info", "--system", "--show-location", app.name()])?;
        let facts = App::read(app.name(), app.commit(), Path::new(folder.trim()));
        Flatpak::run(&[&["uninstall"], &options[..], &["--no-related", app.name()]].concat())?;
        facts
    }

    fn file(&self, app: &Entry) -> PathBuf {
        self.facts.join(format!(
            "{}-{}.json",
            app.remote(),
            app.name().replace('/', "-")
        ))
    }
}
