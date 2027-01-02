//! The person's half, which GameMode, derisk or the person runs.

use std::{path::PathBuf, process::Command};

use losos_focus::{Holder, Holders};
use miette::{miette, IntoDiagnostic};
use tracing::{info, warn};

use crate::units::{pause, resume, state, systemctl};

/// The person whose session this runs in.
pub struct Person {
    /// Ours in their runtime directory, which goes when they log out, as
    /// their units do.
    directory: PathBuf,
    name: String,
}

impl Person {
    pub fn here() -> miette::Result<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .ok_or_else(|| miette!("XDG_RUNTIME_DIR is not set: not in a session"))?;
        let name = std::env::var("USER")
            .ok()
            .or_else(|| {
                let out = Command::new("id").arg("-un").output().ok()?;
                Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
            })
            .ok_or_else(|| miette!("cannot tell who is running this"))?;
        let directory = PathBuf::from(runtime).join("losos-focus");
        Ok(Self { directory, name })
    }

    pub fn start(&self, holder: Holder, units: &[&str]) -> miette::Result<()> {
        let holders = Holders::open(&self.directory).into_diagnostic()?;
        holders.add(holder).into_diagnostic()?;
        // The person's half first: it needs nobody's permission, so even when
        // the system's half is refused the indexer and backups wait.
        if let Err(e) = pause(&["--user"], Self::slice(), units, &self.stopped()) {
            warn!("{e:?}");
        }
        // --no-block: GameMode waits for this script, and the program that
        // asked for focus waits for GameMode.
        systemctl(&["--no-block", "start", &self.unit(holder)?])?;
        info!("focus is on, by {}", holder.key());
        Ok(())
    }

    pub fn stop(&self, holder: Holder) -> miette::Result<()> {
        let holders = Holders::open(&self.directory).into_diagnostic()?;
        holders.remove(holder).into_diagnostic()?;
        let left = holders.now();
        if left.is_empty() {
            if let Err(e) = resume(&["--user"], Self::slice(), &self.stopped()) {
                warn!("{e:?}");
            }
        }
        // Two may have the system's half on through the same unit.
        let template = holder.template();
        if left.iter().all(|other| other.template() != template) {
            systemctl(&["--no-block", "stop", &self.unit(holder)?])?;
        }
        if let Some(other) = left.first() {
            info!("focus is still on, by {}", other.key());
        } else {
            info!("focus is off");
        }
        Ok(())
    }

    pub fn status(&self) -> miette::Result<()> {
        let slice = Self::slice();
        println!("{slice}: {}", state(&["--user"], slice, "FreezerState"));
        for holder in [Holder::GameMode, Holder::Fullscreen] {
            let unit = self.unit(holder)?;
            println!("{unit}: {}", state(&[], &unit, "ActiveState"));
        }
        Ok(())
    }

    /// systemd's own slice for a person's background work; focus.nix moves
    /// their indexer, backups and watchers into it.
    fn slice() -> &'static str {
        "background.slice"
    }

    /// Where `start` records the person's units it stopped.
    fn stopped(&self) -> PathBuf {
        self.directory.join("stopped")
    }

    /// The person's system unit for `holder`, which polkit lets only them
    /// start.
    fn unit(&self, holder: Holder) -> miette::Result<String> {
        losos_focus::instance(holder, &self.name)
            .ok_or_else(|| miette!("{:?} is not an account name", self.name))
    }
}
