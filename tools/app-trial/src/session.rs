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
    pub fn start(app: &str, out: &str) -> Failure {
        let config = match Self::config(app, out) {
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

    fn config(app: &str, out: &str) -> Result<PathBuf, Failure> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or("no runtime folder")?;
        let config = Path::new(&runtime).join("sway.conf");
        let program = std::env::current_exe()?;
        // Windows as large as they want to be, and no frames around them.
        let settings = format!(
            "output HEADLESS-1 resolution 1280x800\n\
             default_border none\n\
             default_floating_border none\n\
             for_window [app_id=\".*\"] floating enable\n\
             for_window [class=\".*\"] floating enable\n\
             exec \"{}\" watch \"{app}\" \"{out}\"\n",
            program.display()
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
    windows: Vec<Window>,
}

impl Watch {
    /// How long an app has. A first start may download things.
    const fn patience() -> Duration {
        Duration::from_secs(60)
    }

    /// How long its window has to be there.
    const fn proof() -> Duration {
        Duration::from_secs(5)
    }

    /// Opens the app, writes down what came of it, and ends Sway.
    pub fn over(app: &str, out: &str) -> Result<(), Failure> {
        let mut watch = Self {
            out: out.into(),
            started: Instant::now(),
            window_ms: None,
            drawn_ms: None,
            good: None,
            windows: Vec::new(),
        };
        let seen = watch.open(app);
        let seen = seen.unwrap_or_else(|failure| Seen::broken(failure.to_string()));
        fs::write(watch.out.join("seen.json"), serde_json::to_vec(&seen)?)?;
        // This program is one of what Sway takes with it.
        Command::new("swaymsg").arg("exit").status()?;
        Ok(())
    }

    fn open(&mut self, app: &str) -> Result<Seen, Failure> {
        let known = ["WAYLAND_DISPLAY", "DISPLAY", "XDG_CURRENT_DESKTOP"];
        Program::output(Command::new("dbus-update-activation-environment").args(known))?;
        let log = File::create(self.out.join("said.log"))?;
        self.started = Instant::now();
        let mut program = Command::new("flatpak")
            .args(["run", app])
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        let mut exit = None;
        while self.started.elapsed() < Self::patience() {
            thread::sleep(Duration::from_millis(100));
            exit = program.try_wait()?;
            if exit.is_some() || self.look()? {
                break;
            }
        }
        let outcome = match (exit, self.window_ms) {
            (Some(_), _) => Outcome::Ended,
            _ if self.proven() => Outcome::Opened,
            (None, Some(_)) if !self.windows.is_empty() => Outcome::Empty,
            _ => Outcome::NoWindow,
        };
        // For a person who reads the report.
        Program::output(Command::new("grim").arg(self.out.join("screen.png")))?;
        Ok(Seen {
            outcome,
            window_ms: self.window_ms,
            drawn_ms: self.drawn_ms,
            windows: self.windows.iter().map(|w| w.title.clone()).collect(),
            exit: exit.and_then(|status| status.code()),
            said: Self::end_of(&fs::read(self.out.join("said.log"))?),
        })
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
    fn end_of(log: &[u8]) -> Vec<String> {
        let text = String::from_utf8_lossy(&log[log.len().saturating_sub(20_000)..]);
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let last = lines[lines.len().saturating_sub(12)..].iter();
        last.map(|line| line.chars().take(300).collect()).collect()
    }
}
