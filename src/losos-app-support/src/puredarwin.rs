//! `PureDarwin`, which a PC that is not a Mac can run in macOS's place
//! (docs/macos-apps.md#puredarwin): puredarwin.sh's files and unit.

use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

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
    /// Its screen can be shown.
    pub screen: bool,
}

impl PureDarwin {
    const UNIT: &str = "puredarwin.service";
    /// The download in full, from the release puredarwin.nix names. Only the
    /// progress bar uses it.
    const BYTES: u64 = 658_213_154;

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
            screen: Self::socket().exists(),
        }
    }

    fn socket() -> PathBuf {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
        PathBuf::from(runtime).join("puredarwin/screen")
    }

    pub fn status(&self) -> Status {
        let status = match (self.disk, self.unit) {
            (true, Unit::Active) if self.screen => Status::new(State::Running, ""),
            (true, Unit::Active) => Status::new(State::Starting, "PureDarwin is starting"),
            (true, _) => Status::new(State::Off, ""),
            (false, Unit::Active) => self.setting_up(),
            (false, Unit::Idle) => Status::new(State::New, ""),
            (false, Unit::Failed) => Status::new(
                State::Failed,
                "PureDarwin's download or its disk did not finish. Trying again carries on \
                 from where it stopped.",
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
            (1, "Making its disk".to_owned(), None)
        } else if have == Self::BYTES {
            (0, "Checking the download".to_owned(), None)
        } else {
            let detail = format!(
                "Downloading PureDarwin: {} of {}",
                Size(have),
                Size(Self::BYTES)
            );
            (0, detail, Some(Size(have).percent_of(Size(Self::BYTES))))
        };
        Status {
            step: Some(step),
            steps: vec!["Download PureDarwin".to_owned(), "Make its disk".to_owned()],
            percent,
            ..Status::new(State::SettingUp, detail)
        }
    }

    pub fn act(act: Act) -> Result<(), String> {
        match act {
            Act::SetUp => Self::show_apart(),
            Act::Start => Self::start(),
            Act::Stop => Tool::new("puredarwin", ["stop"]).run(),
            Act::Screen => Tool::new("puredarwin", ["show"]).run(),
            // Its own unit goes on with a download when the person opens it.
            Act::Resume | Act::Room => Ok(()),
            Act::Ready | Act::Wait => Err("PureDarwin has no app server".to_owned()),
        }
    }

    /// `puredarwin show` in a unit of its own, since its window stays open
    /// for as long as the person likes.
    fn show_apart() -> Result<(), String> {
        let unit = ["--user", "--collect", "--quiet", "--slice=app.slice", "--"];
        Tool::new(
            "systemd-run",
            unit.into_iter().chain(["puredarwin", "show"]),
        )
        .run()
    }

    /// Everything it opens is in its one window, so starting it shows that.
    fn start() -> Result<(), String> {
        const PATIENCE: Duration = Duration::from_mins(1);
        Tool::new("systemctl", ["--user", "start", Self::UNIT]).run()?;
        let started = Instant::now();
        while !Self::socket().exists() {
            if Unit::named(Self::UNIT) != Unit::Active || started.elapsed() > PATIENCE {
                return Err("PureDarwin could not start".to_owned());
            }
            thread::sleep(Duration::from_millis(200));
        }
        Self::show_apart()
    }
}

#[cfg(test)]
mod tests;
