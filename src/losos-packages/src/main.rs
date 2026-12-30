//! The package portal (docs/packages.md): any app hands it a package, and it
//! opens in the system it is for. `serve` is the portal, `open` asks it for
//! files as an app would, and `type` says what a package is to `xdg-mime`.

mod bytes;
mod client;
mod desk;
mod guest;
mod kind;
mod name;
mod notice;
mod origin;
mod portal;
mod problem;
mod program;
mod request;
mod stage;
mod status;
mod system;
mod zip;

use std::{
    fs::File,
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
};

use losos_asking::Installations;
use losos_trace::Stderr;

use crate::{client::Client, desk::Desk, kind::Kind, portal::Portal, stage::Stage};

/// What the command line asks for.
enum Order<'a> {
    /// With the portal backend whose dialog asks the person.
    Serve(&'a str),
    Open(&'a [String]),
    Type(&'a Path),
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
            _ => None,
        }
    }

    fn obey(&self) -> Result<(), String> {
        match self {
            Self::Serve(backend) => Self::serve(backend).map_err(|e| e.to_string()),
            Self::Open(files) => Self::open(files),
            Self::Type(file) => Self::say_type(file),
        }
    }

    fn serve(backend: &str) -> zbus::Result<()> {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let cache =
            std::env::var_os("XDG_CACHE_HOME").map_or_else(|| home.join(".cache"), PathBuf::from);
        let bus = Portal::connect()?;
        let desk = Desk::new(
            bus.clone(),
            backend.to_owned(),
            Installations::of_home(&home),
            Stage::new(cache.join("losos-packages")),
        );
        Portal::serve(&bus, desk)?;
        loop {
            thread::park();
        }
    }

    fn say_type(file: &Path) -> Result<(), String> {
        let kind = File::open(file).and_then(|file| Kind::of(&file));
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
    Stderr::init("warn,losos_packages=info");
    let words: Vec<String> = std::env::args().skip(1).collect();
    let Some(order) = Order::parse(&words) else {
        eprintln!("usage: losos-packages serve [BACKEND] | open FILE... | type FILE");
        return ExitCode::from(2);
    };
    match order.obey() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("losos-packages: {why}");
            ExitCode::FAILURE
        }
    }
}
