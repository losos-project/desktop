//! The first time: a system is downloaded from Apple and unpacked. None of
//! its programs runs until it is started.

use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use losos_words::t;

use crate::{
    fetch::Fetch, firmware::Firmware, licence::Licence, places::Places, size::Size, system::System,
    tool::Tool,
};

/// The setup of a system, which `apple-system-setup@` runs.
pub struct Setup(System);

impl Setup {
    pub const fn of(system: System) -> Self {
        Self(system)
    }

    /// Everything there is to do, leaving the reason when it fails.
    pub fn run(&self) -> Result<(), String> {
        let places = Places::of(self.0);
        places.make().map_err(|error| error.to_string())?;
        places.give_up("");
        let name = self.0.name();
        let done = self.steps(&places);
        match &done {
            Ok(true) => Self::tell(&t!("%{name} is ready", name), t!("Start it from its app.")),
            // Nothing was begun, as the person chose.
            Ok(false) => {}
            Err(why) => {
                places.give_up(why);
                Self::tell(&t!("%{name} could not be set up", name), why);
            }
        }
        done.map(drop)
    }

    /// Whether the system is set up now, which the person may not want.
    fn steps(&self, places: &Places) -> Result<bool, String> {
        if places.is_set_up() {
            return Ok(true);
        }
        if !Licence::agree(self.0, places)? {
            return Ok(false);
        }
        self.has_room(places)?;
        Fetch::new(Firmware::of(self.0), &places.firmware()).run()?;
        self.unpack(places).map(|()| true)
    }

    /// Whether what is left to do fits on the disk.
    fn has_room(&self, places: &Places) -> Result<(), String> {
        let df = ["--output=avail", "--block-size=1", "--"].map(AsRef::as_ref);
        let table = Tool::new("df", df.into_iter().chain([places.data().as_os_str()])).read();
        let Some(free) = table.and_then(|table| table.lines().nth(1)?.trim().parse::<u64>().ok())
        else {
            return Ok(());
        };
        let needed = self.0.gigabytes() * 1_000_000_000;
        let left = needed.saturating_sub(places.downloaded());
        if free >= left {
            return Ok(());
        }
        Err(t!(
            "%{name} needs %{needed} of free space to set itself up, and there is %{free}.",
            name = self.0.name(),
            needed = Size::of(left),
            free = Size::of(free)
        ))
    }

    /// Makes the system's root, and removes the download.
    fn unpack(&self, places: &Places) -> Result<(), String> {
        let failed = || t!("%{name} could not be unpacked", name = self.0.name());
        // A power cut leaves how far an earlier one came, and this one
        // begins again.
        let _ = fs::remove_file(places.progress());
        let mut unpacking = Command::new("fwprep")
            .arg("install")
            .args(["-device", self.0.device(), "-firmware"])
            .arg(places.firmware())
            .arg("-root")
            .arg(places.root())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("{}: {error}", failed()))?;
        if let Some(said) = unpacking.stdout.take() {
            Self::follow(places, BufReader::new(said));
        }
        let ended = unpacking.wait().map_err(|error| error.to_string())?;
        // Nothing to tell the progress of any more.
        let _ = fs::remove_file(places.progress());
        ended.success().then_some(()).ok_or_else(failed)
    }

    /// Keeps how many bytes are unpacked where `status` finds it. `fwprep`
    /// counts each of the system's parts from nothing.
    fn follow(places: &Places, said: impl BufRead) {
        let mut written = None::<Instant>;
        let (mut before, mut last) = (0, 0);
        for line in said.lines().map_while(Result::ok) {
            let Some(bytes) = Self::progress(&line) else {
                continue;
            };
            if bytes < last {
                before += last;
            }
            last = bytes;
            if written.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
                // The setup goes on without anyone looking.
                let _ = fs::write(places.progress(), (before + last).to_string());
                written = Some(Instant::now());
            }
        }
    }

    /// The bytes in a line `progress BYTES FILES`.
    fn progress(line: &str) -> Option<u64> {
        let mut words = line.strip_prefix("progress ")?.split(' ');
        words.next()?.parse().ok()
    }

    fn tell(title: &str, text: &str) {
        // Told in the app as well.
        let _ = Tool::new(
            "notify-send",
            ["--app-name=LosOS", "--icon=computer", title, text],
        )
        .run();
    }
}

#[cfg(test)]
mod tests;
