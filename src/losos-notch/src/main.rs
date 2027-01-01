//! Finds out whether this laptop's display has a notch (docs/notch.md): it
//! searches for pictures of the model through a SearXNG on this computer, and
//! measures their previews. The unit's state folder (notch.nix) then holds
//! `width`, the notch's share of the display's width in thousandths.

mod answer;
mod bezel;
mod error;
mod found;
mod laptop;
mod notch;
mod picture;
mod pictures;
mod searxng;
#[cfg(test)]
mod tests;
mod votes;

use std::{path::PathBuf, process::ExitCode};

use crate::{
    error::Error, found::Found, laptop::Laptop, pictures::Pictures, searxng::Searxng, votes::Votes,
};

/// Looks the laptop up, unless that was done before.
struct Lookup {
    found: Found,
    /// Where SearXNG listens while this runs.
    socket: PathBuf,
}

impl Lookup {
    /// With the folders that systemd made for the unit.
    fn from_unit() -> Result<Self, Error> {
        let folder = |name| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .ok_or(Error::NoFolder(name))
        };
        Ok(Self {
            found: Found::in_folder(&folder("STATE_DIRECTORY")?),
            socket: folder("RUNTIME_DIRECTORY")?.join("search"),
        })
    }

    /// What it did, for the journal.
    fn run(&self) -> Result<String, Error> {
        let Some(laptop) = Laptop::here()? else {
            return Ok("This is not a laptop.".to_owned());
        };
        if self.found.is_for(&laptop) {
            return Ok(format!("{laptop} was looked up before."));
        }
        let answer = Searxng::start(&self.socket)?.pictures_of(&laptop)?;
        let pictures = Pictures::of(&laptop, answer);
        let votes = Votes::from(pictures.measured()?);
        self.found.keep(&laptop, votes.width())?;
        Ok(format!("{laptop}: {votes}"))
    }
}

fn main() -> ExitCode {
    match Lookup::from_unit().and_then(|lookup| lookup.run()) {
        Ok(done) => {
            println!("{done}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
