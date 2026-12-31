//! One app in a desktop session of its own.

use std::{
    fs::{self, File},
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::{
    Failure,
    program::Program,
    screen::Window,
    seen::{Outcome, Seen},
};

pub struct Session;

impl Session {
    /// Becomes Sway, on no real screen, which starts [`Watch`] so that it
    /// and the app know the displays.
    pub fn start(out: &str, program: &[&str]) -> Failure {
        let config = match Self::config(out, program) {
            Ok(config) => config,
            Err(failure) => return failure,
        };
        let sway = Command::new("sway")
            .arg("--config")
            .arg(config)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_RENDERER", "pixman")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .exec();
        sway.into()
    }

    fn config(out: &str, program: &[&str]) -> Result<PathBuf, Failure> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or("no runtime folder")?;
        let config = Path::new(&runtime).join("sway.conf");
        let watch = std::env::current_exe()?;
        let words = program.iter().map(|word| format!("\"{word}\""));
        let words: Vec<String> = words.collect();
        // Windows as large as they want to be, and no frames around them.
        let settings = format!(
            "output HEADLESS-1 resolution 1280x800\n\
             default_border none\n\
             default_floating_border none\n\
             for_window [app_id=\".*\"] floating enable\n\
             for_window [class=\".*\"] floating enable\n\
             exec \"{}\" watch \"{out}\" {}\n",
            watch.display(),
            words.join(" ")
        );
        fs::write(&config, settings)?;
        Ok(config)
    }
}

/// The app as it runs.
pub struct Watch {
    out: PathBuf,
    started: Instant,
    window_ms: Option<u64>,
    drawn_ms: Option<u64>,
    /// Since when it has had a window with something in it.
    good: Option<Instant>,
    /// When it last had a window at all.
    last: Option<Instant>,
    windows: Vec<Window>,
}

impl Watch {
    /// How long an app has: a minute, as a first start may download things,
    /// and then the time its window has to be there.
    const fn patience() -> Duration {
        Duration::from_secs(80)
    }

    /// How long its window has to be there. An app's start screen can stay for
    /// ten seconds, and the app still end after it.
    const fn proof() -> Duration {
        Duration::from_secs(20)
    }

    /// How long an app may be without a window after what started it has
    /// ended well. Visual Studio Code goes on by itself like that.
    const fn pause() -> Duration {
        Duration::from_secs(10)
    }

    /// Opens the app, writes down what came of it, and ends Sway.
    pub fn over(out: &str, program: &[&str]) -> Result<(), Failure> {
        let mut watch = Self {
            out: out.into(),
            started: Instant::now(),
            window_ms: None,
            drawn_ms: None,
            good: None,
            last: None,
            windows: Vec::new(),
        };
        let seen = watch.open(program);
        let seen = seen.unwrap_or_else(|failure| Seen::broken(failure.to_string()));
        fs::write(watch.out.join("seen.json"), serde_json::to_vec(&seen)?)?;
        // This program is one of what Sway takes with it.
        Command::new("swaymsg").arg("exit").status()?;
        Ok(())
    }

    fn open(&mut self, program: &[&str]) -> Result<Seen, Failure> {
        let (name, words) = program.split_first().ok_or("there is no program")?;
        let known = ["WAYLAND_DISPLAY", "DISPLAY", "XDG_CURRENT_DESKTOP"];
        Program::output(Command::new("dbus-update-activation-environment").args(known))?;
        let log = File::create(self.out.join("said.log"))?;
        self.started = Instant::now();
        let mut program = Command::new(name)
            .args(words)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        let mut exit = None;
        let mut left = None;
        let mut over = false;
        while !over && !self.look()? && self.started.elapsed() < Self::patience() {
            thread::sleep(Duration::from_millis(100));
            exit = program.try_wait()?;
            over = exit.is_some_and(|status| {
                let left = *left.get_or_insert_with(Instant::now);
                let last = self.last.map_or(left, |last| last.max(left));
                !status.success() || last.elapsed() >= Self::pause()
            });
        }
        let outcome = match self.window_ms {
            _ if over => Outcome::Ended,
            _ if self.proven() => Outcome::Opened,
            Some(_) => Outcome::Empty,
            None => Outcome::NoWindow,
        };
        // For a person who reads the report.
        Program::output(Command::new("grim").arg(self.out.join("screen.png")))?;
        let said = Self::end_of(&fs::read(self.out.join("said.log"))?);
        let titles = self.windows.iter().map(|window| window.title().to_owned());
        // Its windows would be gone in a moment, and it with them. The app
        // support of a Linux system ends the app in the machine then.
        if exit.is_none() {
            program.kill()?;
        }
        Ok(Seen::new(outcome, said)
            .with(titles.collect(), self.window_ms, self.drawn_ms)
            .ended(exit.and_then(|status| status.code())))
    }

    fn proven(&self) -> bool {
        self.good
            .is_some_and(|since| since.elapsed() >= Self::proof())
    }

    /// Whether it has shown for long enough that it works.
    fn look(&mut self) -> Result<bool, Failure> {
        let now = u64::try_from(self.started.elapsed().as_millis())?;
        let windows = Window::all()?;
        if windows.is_empty() {
            self.good = None;
            return Ok(false);
        }
        self.windows = windows;
        self.last = Some(Instant::now());
        self.window_ms.get_or_insert(now);
        let mut drawn = false;
        for window in &self.windows {
            drawn = drawn || window.drawn()?;
        }
        if drawn {
            self.drawn_ms.get_or_insert(now);
            self.good.get_or_insert_with(Instant::now);
        } else {
            self.good = None;
        }
        Ok(self.proven())
    }

    /// Its last lines, each cut short.
    pub fn end_of(log: &[u8]) -> Vec<String> {
        let text = String::from_utf8_lossy(&log[log.len().saturating_sub(20_000)..]);
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let last = lines[lines.len().saturating_sub(12)..].iter();
        last.map(|line| line.chars().take(300).collect()).collect()
    }
}
