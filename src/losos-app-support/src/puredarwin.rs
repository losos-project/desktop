//! `PureDarwin`, which a PC that is not a Mac can run in macOS's place
//! (docs/macos-apps.md#puredarwin): puredarwin.sh's files and unit.

use std::{path::Path, time::Duration};

use app_windows_machine::Machine;
use losos_words::t;

use crate::{
    act::Act,
    observe::Unit,
    places::Places,
    size::Size,
    status::{Runs, State, Status},
    tool::Tool,
};

/// What `puredarwin.service` and its files show of it.
#[derive(Clone, Debug)]
pub struct PureDarwin {
    pub unit: Unit,
    /// Its disk is made, which ends its setup.
    pub disk: bool,
    /// The disk is being made from the download.
    pub making: bool,
    /// Bytes downloaded so far.
    pub downloaded: u64,
    /// Its app server is up, so its apps can be opened.
    pub answers: bool,
}

impl PureDarwin {
    const UNIT: &str = "puredarwin.service";
    /// The download in full, from the release puredarwin.nix names. Only the
    /// progress bar uses it.
    const BYTES: u64 = 658_213_154;

    fn machine() -> Machine {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
        Machine::new(
            "PureDarwin",
            Self::UNIT,
            &Path::new(&runtime).join("puredarwin"),
        )
    }

    pub fn observe() -> Self {
        let data = Places::named("puredarwin").data();
        Self {
            unit: Unit::named(Self::UNIT),
            disk: data.join("disk.img").exists(),
            making: data.join("disk.img.new").exists(),
            downloaded: data
                .join("download.img.zst")
                .metadata()
                .map_or(0, |file| file.len()),
            answers: Self::machine().answers(),
        }
    }

    pub fn status(&self) -> Status {
        let status = match (self.disk, self.unit) {
            (true, Unit::Active) if self.answers => Status::new(State::Running, ""),
            (true, Unit::Active) => Status::new(State::Starting, t!("PureDarwin is starting")),
            (true, _) => Status::new(State::Off, ""),
            (false, Unit::Active) => self.setting_up(),
            (false, Unit::Idle) => Status::new(State::New, ""),
            (false, Unit::Failed) => Status::new(
                State::Failed,
                t!(
                    "PureDarwin's download or its disk did not finish. Trying again carries on \
                     from where it stopped."
                ),
            ),
        };
        Status {
            system: Some(Runs::PureDarwin),
            ..status
        }
    }

    fn setting_up(&self) -> Status {
        let have = self.downloaded.min(Self::BYTES);
        let (step, detail, percent) = if self.making {
            (1, t!("Making its disk").to_owned(), None)
        } else if have == Self::BYTES {
            (0, t!("Checking the download").to_owned(), None)
        } else {
            let detail = t!(
                "Downloading PureDarwin: %{have} of %{whole}",
                have = Size(have),
                whole = Size(Self::BYTES)
            );
            (0, detail, Some(Size(have).percent_of(Size(Self::BYTES))))
        };
        Status {
            step: Some(step),
            steps: vec![
                t!("Download PureDarwin").to_owned(),
                t!("Make its disk").to_owned(),
            ],
            percent,
            ..Status::new(State::SettingUp, detail)
        }
    }

    pub fn act(act: Act) -> Result<(), String> {
        match act {
            Act::SetUp => Self::set_up(),
            Act::Start => {
                Self::set_up()?;
                Self::wait(Duration::from_mins(5))
            }
            Act::Stop => Tool::new("puredarwin", ["stop"]).run(),
            Act::Screen => Tool::new("puredarwin", ["show"]).run(),
            // Its own unit goes on with a download when the person opens it.
            Act::Resume | Act::Room => Ok(()),
            Act::Ready if Self::machine().answers() => Ok(()),
            Act::Ready => Err(t!("PureDarwin is not ready").to_owned()),
            Act::Wait => Self::wait(Duration::MAX),
        }
    }

    /// Starts its unit, which makes its disk first if there is none, and
    /// carries on by itself. Its apps are in the app grid once it is up.
    fn set_up() -> Result<(), String> {
        // Only a unit that failed has something to reset.
        let _ = Tool::new("systemctl", ["--user", "reset-failed", Self::UNIT]).run();
        Tool::new("systemctl", ["--user", "start", Self::UNIT]).run()
    }

    /// Waits until its apps can be opened.
    fn wait(patience: Duration) -> Result<(), String> {
        let there = Self::machine().wait(patience);
        there.map(drop).map_err(|why| why.to_string())
    }
}

#[cfg(test)]
mod tests;
