//! What the command line asks for.

use std::{path::Path, process::ExitCode};

use losos_words::t;

use crate::{
    folders::Folder, link::Link, lock::Lock, mount::Mount, notice::Notice, parcel::Parcel,
    places::Places, router::Router, system::System,
};

/// An order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Order<'a> {
    /// Opens files, with one app if it is named. That app is kept as the one
    /// for such files if `always`.
    Open {
        files: Vec<&'a str>,
        with: Option<&'a str>,
        always: bool,
    },
    /// Prints a file's type, then the apps that open it.
    Apps(&'a str),
    /// Has an app open a type from now on.
    Default(&'a str, &'a str),
    /// Prints the places with files: key, name, and folder if it is open.
    Systems,
    /// Opens one, and prints its folder.
    Files(&'a str),
    /// Ends the connection to its files, so that it can stop or sleep.
    Close(System),
    /// Succeeds while a saved file is on its way back.
    Busy(System),
    /// What the entries of a system's apps run.
    In(System, &'a str, Option<&'a str>),
    /// Copies a file or a folder into a system, and prints its path there.
    Put(System, &'a str),
    /// What `losos-router-files@.service` runs.
    Hold(System),
    /// What sshfs runs for a connection.
    Link(System),
    /// And once the unit has ended.
    Release(System),
}

impl<'a> Order<'a> {
    pub fn parse(words: &[&'a str]) -> Option<Self> {
        Some(match words {
            ["open", rest @ ..] => return Self::opening(rest),
            ["apps", file] => Self::Apps(file),
            ["default", kind, app] => Self::Default(kind, app),
            ["systems"] => Self::Systems,
            ["files", key] => Self::Files(key),
            ["close", key] => Self::Close(System::named(key)?),
            ["busy", key] => Self::Busy(System::named(key)?),
            ["in", key, app] => Self::In(System::named(key)?, app, None),
            ["in", key, app, file] => Self::In(System::named(key)?, app, Some(file)),
            ["put", key, path] => Self::Put(System::named(key)?, path),
            ["hold", key] => Self::Hold(System::named(key)?),
            // sshfs adds what it would tell ssh.
            ["link", key, ..] => Self::Link(System::named(key)?),
            ["release", key] => Self::Release(System::named(key)?),
            _ => return None,
        })
    }

    fn opening(mut words: &[&'a str]) -> Option<Self> {
        let (mut with, mut always) = (None, false);
        loop {
            words = match words {
                ["--with", app, rest @ ..] => {
                    with = Some(*app);
                    rest
                }
                ["--always", rest @ ..] => {
                    always = true;
                    rest
                }
                ["--", rest @ ..] => {
                    words = rest;
                    break;
                }
                _ => break,
            };
        }
        let files = words.to_vec();
        (!files.is_empty()).then_some(Self::Open {
            files,
            with,
            always,
        })
    }

    pub fn obey(&self) -> ExitCode {
        let done = match self {
            Self::Busy(system) => {
                return if Lock::is_busy(*system, &Places::here()) {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }
            Self::Hold(system) => Err(Mount::of(*system, &Places::here()).hold()),
            Self::Link(system) => Err(Link::to(*system).serve()),
            Self::Release(system) => {
                Mount::of(*system, &Places::here()).release();
                Ok(())
            }
            Self::Close(system) => Link::cut(&Mount::unit(*system)),
            Self::Systems => {
                for folder in Folder::all(&Places::here()) {
                    println!("{}", folder.line());
                }
                Ok(())
            }
            Self::Files(key) => {
                let folder = Folder::open(key, &Places::here());
                folder.map(|folder| println!("{}", folder.display()))
            }
            Self::Put(system, path) => {
                let there = Parcel::to(*system, &Places::here()).put(Path::new(path));
                there.map(|there| println!("{there}"))
            }
            Self::Apps(file) => Self::list(file),
            Self::Default(kind, app) => Router::new(Places::here()).choose(kind, app),
            Self::Open {
                files,
                with,
                always,
            } => {
                let router = Router::new(Places::here());
                let mut opened = files.iter().map(|file| router.open(file, *with, *always));
                Self::told(opened.try_for_each(|one| one))
            }
            Self::In(system, app, file) => Self::told(Router::open_in(*system, app, *file)),
        };
        match done {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("losos-router: {why}");
                ExitCode::FAILURE
            }
        }
    }

    /// Tells the person too, who most of the time clicked something.
    fn told(done: Result<(), String>) -> Result<(), String> {
        if let Err(why) = &done {
            Notice::new(t!("The file did not open"), why).show();
        }
        done
    }

    /// The type on the first line, then the apps with their id, name, icon
    /// and system.
    fn list(file: &str) -> Result<(), String> {
        let router = Router::new(Places::here());
        let (kind, apps) = router.apps(Path::new(file))?;
        println!("{kind}");
        for app in apps {
            let system = app.system().map_or("", System::name);
            println!("{}\t{}\t{}\t{system}", app.id(), app.name(), app.icon());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
