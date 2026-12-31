//! Opening one job's apps, one after the other.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::Child,
    thread::sleep,
    time::{Duration, Instant},
};

use crate::{
    Failure,
    phone::{Install, Phone},
    result::{Opening, Outcome, Trial},
    window::Window,
};

pub struct Stage {
    phone: Phone,
    /// What was on it before any of the apps.
    own: HashSet<String>,
    /// The folder losos-catalogues writes.
    lists: PathBuf,
    out: PathBuf,
}

/// What has been seen of an app since it was opened.
#[derive(Default)]
struct Seen {
    window: bool,
    alive: bool,
    drawn_since: Option<Instant>,
}

/// How long something may take, in seconds.
enum Wait {
    /// An app has this long to show something.
    Patience = 60,
    /// It then has to go on showing something for this long.
    Stays = 5,
}

impl Wait {
    fn long(self) -> Duration {
        Duration::from_secs(self as u64)
    }
}

impl Stage {
    pub fn set(lists: &Path, out: &Path) -> Result<Self, Failure> {
        fs::create_dir_all(out)?;
        let phone = Phone::running()?;
        Ok(Self {
            own: phone.packages()?,
            phone,
            lists: lists.to_owned(),
            out: out.to_owned(),
        })
    }

    /// Tries each app, and writes each result as it comes, so that a job
    /// that ends early leaves what it knows. Fails when none opens: the
    /// fault is this computer's or the Pixel's then, and not the apps'.
    pub fn open(&self, apps: &[&str]) -> Result<(), Failure> {
        let mut any = false;
        for app in apps {
            let trial = self.persist(app)?;
            any |= trial.outcome() == Outcome::Opened;
            println!("{app} {}: {}", trial.version(), trial.outcome().words());
            fs::write(self.file(app, "json"), serde_json::to_vec_pretty(&trial)?)?;
        }
        if any {
            Ok(())
        } else {
            Err("no app opens in the Pixel here".into())
        }
    }

    /// The emulator itself crashes now and then, which says nothing of the
    /// app: the Pixel is started again and the app tried once more.
    fn persist(&self, app: &str) -> Result<Trial, Failure> {
        let mut why = String::new();
        for _ in 0..2 {
            match self.attempt(app) {
                Ok(trial) => return Ok(trial),
                Err(error) => why = format!("the Pixel stopped: {error}"),
            }
            eprintln!("{app}: {why}");
            self.phone.start_again(&self.own)?;
        }
        Ok(Trial::untried(app, why))
    }

    fn file(&self, app: &str, ending: &str) -> PathBuf {
        self.out.join(format!("{}.{ending}", app.replace('/', "_")))
    }

    fn attempt(&self, app: &str) -> Result<Trial, Failure> {
        let since = Instant::now();
        let mut trial = Trial::new(app);
        let installed = self.phone.install(app)?;
        trial.install_took(since.elapsed().as_secs());
        let (outcome, why) = match installed {
            Install::Done(package) => {
                trial.is_version(self.phone.version(&package)?);
                // One that fails gets a second try, as the phone may have
                // been busy with the install before.
                for second in [false, true] {
                    if trial.came_to(self.once(app, &package, second)?) {
                        break;
                    }
                }
                self.phone.remove(&package)?;
                trial.is_package(package);
                return Ok(trial);
            }
            Install::Refused(why) => {
                trial.is_version(self.listed(app).unwrap_or_default());
                (Outcome::Refused, why)
            }
            Install::NotGot(why) => (Outcome::Untested, why),
        };
        trial.came_to(Opening::not(outcome, why));
        Ok(trial)
    }

    /// The version that a list has of an app that isn't on the phone.
    fn listed(&self, app: &str) -> Option<String> {
        let (source, id) = app.split_once('/')?;
        let leads = fs::read(self.lists.join(source).join("installers.json")).ok()?;
        let leads: serde_json::Value = serde_json::from_slice(&leads).ok()?;
        Some(leads[id]["version"].as_str()?.to_owned())
    }

    fn once(&self, app: &str, package: &str, second: bool) -> Result<Opening, Failure> {
        self.phone.forget_log()?;
        let since = Instant::now();
        let mut run = Phone::open(package)?;
        let outcome = self.watch(package, &mut run);
        let ending = if second { "2.png" } else { "png" };
        if let Err(error) = Window::keep(&self.file(app, ending)) {
            eprintln!("{app}: no picture: {error}");
        }
        let said = if outcome == Outcome::Opened {
            Vec::new()
        } else {
            self.phone.said(package)
        };
        let _ = run.kill();
        let _ = run.wait();
        self.phone.shell(&["am", "force-stop", package])?;
        Ok(Opening::new(outcome, since.elapsed().as_secs(), said))
    }

    /// What a window that something is drawn in came to.
    fn shown(&self, package: &str) -> Outcome {
        let windows = self.phone.windows();
        if windows.tell_a_stop(package) {
            Outcome::Ended
        } else if windows.hide(package) {
            Outcome::Empty
        } else {
            Outcome::Opened
        }
    }

    fn watch(&self, package: &str, run: &mut Child) -> Outcome {
        let since = Instant::now();
        let mut seen = Seen::default();
        while since.elapsed() < Wait::Patience.long() + Wait::Stays.long() {
            sleep(Duration::from_secs(1));
            let window = Window::of(package);
            seen.window |= window.is_some();
            let alive = self.phone.is_alive(package);
            if seen.alive && !alive {
                return Outcome::Ended;
            }
            seen.alive |= alive;
            // The desktop's window closes when the app's display is gone.
            if seen.alive && !matches!(run.try_wait(), Ok(None)) {
                return Outcome::Ended;
            }
            let drawn = alive && window.is_some_and(|window| window.drawn());
            if drawn && !self.phone.windows().show_a_start(package) {
                let drawn = seen.drawn_since.get_or_insert_with(Instant::now);
                if drawn.elapsed() >= Wait::Stays.long() {
                    return self.shown(package);
                }
            } else {
                seen.drawn_since = None;
            }
        }
        match (seen.window, seen.alive) {
            (true, true) => Outcome::Empty,
            (true, false) => Outcome::Ended, // before the first look
            (false, _) => Outcome::NoWindow,
        }
    }
}
