//! The package portal (docs/packages.md): any app hands it a package, and it
//! opens in the system it is for. `serve` is the portal, `open` asks it for
//! files as an app would, `type` says what a package is to `xdg-mime`, and
//! `about` and `install` are for the Store.

mod archive;
mod beside;
mod client;
mod desk;
mod find;
mod guest;
mod name;
mod notice;
mod origin;
mod portal;
mod problem;
mod request;
mod stage;
mod status;

use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    thread,
};

use losos_asking::Installations;
use losos_trace::Stderr;

use zbus::blocking::Connection;

use crate::{
    archive::Archive, client::Client, desk::Desk, find::Find, origin::Origin, portal::Portal,
    problem::Problem, stage::Stage,
};

/// What the command line asks for.
enum Order<'a> {
    /// With the portal backend whose dialog asks the person.
    Serve(&'a str),
    Open(&'a [String]),
    Type(&'a Path),
    /// What the Store shows of a package, as a line of JSON.
    About(&'a Path),
    /// What the Store's own button does, so nobody is asked again.
    Install(&'a Path),
    /// What the unit that `install` starts runs.
    HandOver(&'a Path),
}

impl<'a> Order<'a> {
    fn parse(words: &'a [String]) -> Option<Self> {
        match words {
            [verb] if verb == "serve" => {
                Some(Self::Serve("org.freedesktop.impl.portal.desktop.losos"))
            }
            [verb, backend] if verb == "serve" => Some(Self::Serve(backend)),
            [verb, files @ ..] if verb == "open" && !files.is_empty() => Some(Self::Open(files)),
            [verb, file] if verb == "type" => Some(Self::Type(file.as_ref())),
            [verb, file] if verb == "about" => Some(Self::About(file.as_ref())),
            [verb, file] if verb == "install" => Some(Self::Install(file.as_ref())),
            [verb, file] if verb == "hand-over" => Some(Self::HandOver(file.as_ref())),
            _ => None,
        }
    }

    fn obey(&self) -> Result<(), String> {
        match self {
            Self::Serve(backend) => Self::serve(backend).map_err(|e| e.to_string()),
            Self::Open(files) => Self::open(files),
            Self::Type(file) => Self::say_type(file),
            Self::About(file) => Self::about(file).map_err(|e| e.to_string()),
            Self::Install(file) => Self::install(file),
            Self::HandOver(file) => Self::hand_over(file),
        }
    }

    fn serve(backend: &str) -> zbus::Result<()> {
        let desk = Self::desk(&Portal::connect()?, backend, "losos-packages");
        let _bus = Portal::serve(desk)?;
        loop {
            thread::park();
        }
    }

    /// A desk whose copies are in the folder `stage` of the person's cache.
    fn desk(bus: &Connection, backend: &str, stage: &str) -> Desk {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let cache =
            std::env::var_os("XDG_CACHE_HOME").map_or_else(|| home.join(".cache"), PathBuf::from);
        Desk::new(
            bus.clone(),
            backend.to_owned(),
            Installations::of_home(&home),
            Stage::new(cache.join(stage)),
        )
    }

    fn about(file: &Path) -> Result<(), Problem> {
        let package = File::open(file)?;
        let find = Find::of(&package, &Origin::Person)?;
        let about = serde_json::to_string(&find.about()).map_err(io::Error::from)?;
        println!("{about}");
        Ok(())
    }

    /// In a unit of its own, as a setup goes on when the Store is closed.
    fn install(file: &Path) -> Result<(), String> {
        let failed = |why: io::Error| format!("{}: {why}", file.display());
        let ended = Command::new("systemd-run")
            .args(["--user", "--quiet", "--collect", "--wait", "--pipe"])
            .args(["--slice=session.slice", "--", "losos-packages", "hand-over"])
            .arg(file.canonicalize().map_err(failed)?)
            .stdin(Stdio::null())
            .output()
            .map_err(failed)?;
        if ended.status.success() {
            return Ok(());
        }
        // After what it logged.
        let said = String::from_utf8_lossy(&ended.stderr);
        let why = said.rsplit_once("error: ").map_or(&*said, |(_, why)| why);
        Err(why.trim().to_owned())
    }

    fn hand_over(file: &Path) -> Result<(), String> {
        let package = File::open(file).map_err(|e| e.to_string())?;
        let bus = Portal::connect().map_err(|e| e.to_string())?;
        // The portal empties its own folder when it starts.
        let stage = format!("losos-packages-{}", std::process::id());
        let done = Self::desk(&bus, "", &stage).install(&package);
        done.map(drop).map_err(|e| e.to_string())
    }

    fn say_type(file: &Path) -> Result<(), String> {
        let kind = File::open(file).and_then(|file| Archive::kind(&file));
        let media_type = kind.map_err(|e| e.to_string())?.media_type();
        println!("{}", media_type.ok_or("not a package")?);
        Ok(())
    }

    /// All at once: one that sets its system up takes an hour.
    fn open(files: &[String]) -> Result<(), String> {
        let open = |file: &String| {
            let client = Client::new().map_err(|e| e.to_string())?;
            let opened = client.open(Path::new(file));
            opened.map_err(|why| format!("{file}: {why}"))
        };
        let failed: Vec<String> = thread::scope(|all| {
            let asked: Vec<_> = files.iter().map(|file| all.spawn(|| open(file))).collect();
            let ended = asked.into_iter().map(thread::ScopedJoinHandle::join);
            ended.filter_map(|one| one.ok()?.err()).collect()
        });
        if failed.is_empty() {
            Ok(())
        } else {
            Err(failed.join("\n"))
        }
    }
}

fn main() -> ExitCode {
    losos_words::Words::speak_environment();
    Stderr::init("warn,losos_packages=info");
    let words: Vec<String> = std::env::args().skip(1).collect();
    let Some(order) = Order::parse(&words) else {
        eprintln!(
            "usage: losos-packages serve [BACKEND] | open FILE... | type FILE | about FILE | install FILE"
        );
        return ExitCode::from(2);
    };
    match order.obey() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("error: {why}");
            ExitCode::FAILURE
        }
    }
}
