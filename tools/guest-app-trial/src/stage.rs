//! Which ways an app is opened, and in what order.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use app_trial::{
    Failure,
    app::App,
    result::{Trial, Verdict},
    seen::{Opening, Outcome, Seen},
    way::{Part, Way},
};
use app_windows_protocol::AppInfo;

use crate::{
    entry::Entry,
    guest::{Guest, Own},
    server::Server,
    watching::{Wait, Watching},
};

pub struct Stage {
    guest: Box<dyn Guest>,
    server: PathBuf,
    out: PathBuf,
}

impl Stage {
    pub fn set(guest: Box<dyn Guest>, server: &Path, out: &Path) -> Result<Self, Failure> {
        fs::create_dir_all(out)?;
        Ok(Self {
            guest,
            server: std::path::absolute(server)?,
            out: std::path::absolute(out)?,
        })
    }

    /// One after another, as they share a screen. First an app that every
    /// such system has: when that doesn't open, no other is to be blamed.
    pub fn open_all(&self, packages: &[String]) -> Result<(), Failure> {
        let known = self.guest.known();
        let entry = Entry::named(&self.apps()?, known);
        let entry = entry.ok_or_else(|| format!("the server doesn't list {known}"))?;
        let opening = self.open(&entry, &self.out.join("known"))?;
        let seen = opening.seen();
        if !seen.opened() {
            let said = seen.said().join(" / ");
            return Err(format!("{known} {}. {said}", seen.outcome().words()).into());
        }
        for package in packages {
            let trial = self.judge(package)?;
            let id = trial.app().id();
            println!("{id}: {:?}", trial.verdict());
            let result = self.out.join(format!("{id}.json"));
            fs::write(result, serde_json::to_vec_pretty(&trial)?)?;
        }
        Ok(())
    }

    fn apps(&self) -> Result<Vec<AppInfo>, Failure> {
        let (_server, mut client) = Server::start(&self.server, &self.out.join("apps"))?;
        client.apps()
    }

    fn judge(&self, package: &str) -> Result<Trial, Failure> {
        let id = format!("{}.{package}", self.guest.name());
        let started = Instant::now();
        let before = self.guest.windows()?;
        let installed = self.install(package);
        let seconds = started.elapsed().as_secs();
        // Some installers start their app.
        self.clear(&before)?;
        let (app, entry) = match installed {
            Ok((version, entry)) => (App::of_system(&id, &version, self.guest.name()), entry),
            Err(why) => {
                let verdict = Verdict::NotInstalled(why.to_string());
                return Ok(Trial::of(App::named(&id), verdict, seconds, Vec::new()));
            }
        };
        let out = self.out.join(&id);
        let first = self.open(&entry, &out.join("0-ours"))?;
        if first.seen().opened() {
            return Ok(Trial::of(app, Verdict::Works, seconds, vec![first]));
        }
        let plain = self.open_plainly(&entry)?;
        if !plain.seen().opened() {
            let openings = vec![first, plain];
            return Ok(Trial::of(app, Verdict::Untested, seconds, openings));
        }
        let again = self.open(&entry, &out.join("2-ours"))?;
        let verdict = if again.seen().opened() {
            Verdict::Works
        } else {
            Verdict::Ours(vec![Part::Server])
        };
        Ok(Trial::of(app, verdict, seconds, vec![first, plain, again]))
    }

    fn install(&self, package: &str) -> Result<(String, Entry), Failure> {
        let before = self.apps()?;
        let version = self.guest.install(package)?;
        // The Start menu shows some a while after they are installed.
        for _ in 0..4 {
            if let Some(entry) = Entry::brought(package, &before, &self.apps()?) {
                return Ok((version, entry));
            }
            thread::sleep(Duration::from_secs(10));
        }
        Err("LosOS's server lists no app of it".into())
    }

    /// As LosOS does it. A server that breaks is the app's result as well.
    fn open(&self, entry: &Entry, out: &Path) -> Result<Opening, Failure> {
        let before = self.guest.windows()?;
        let started = Instant::now();
        let seen = self.watch(entry, out);
        let seen = seen.unwrap_or_else(|failure| Seen::broken(failure.to_string()));
        let opening = Opening::of(Way::Ours, started.elapsed().as_secs(), seen);
        self.clear(&before)?;
        Ok(opening)
    }

    fn watch(&self, entry: &Entry, out: &Path) -> Result<Seen, Failure> {
        let (server, mut client) = Server::start(&self.server, out)?;
        let is_systems = |app: &str| self.guest.is_systems(app);
        let seen = Watching::over(&mut client, &is_systems, entry, out)
            .map_err(|failure| format!("{failure}: {}", server.said().join(" / ")))?;
        let said = [seen.said(), &server.said()].concat();
        Ok(seen.saying(said))
    }

    /// Without LosOS's server, by the windows that the system itself has.
    fn open_plainly(&self, entry: &Entry) -> Result<Opening, Failure> {
        let before = self.guest.windows()?;
        let started = Instant::now();
        let seen = match self.guest.open(entry.id(), entry.name()) {
            Ok(()) => self.watch_plainly(&before)?,
            Err(failure) => Seen::broken(failure.to_string()),
        };
        self.clear(&before)?;
        Ok(Opening::of(Way::Stock, started.elapsed().as_secs(), seen))
    }

    fn watch_plainly(&self, before: &[Own]) -> Result<Seen, Failure> {
        let started = Instant::now();
        let mut since: Option<Instant> = None;
        let mut titles = Vec::new();
        let outcome = loop {
            let open = self.new_windows(before)?;
            since = (!open.is_empty()).then(|| since.unwrap_or_else(Instant::now));
            if !open.is_empty() {
                titles = open.iter().map(|own| own.title().to_owned()).collect();
            }
            if since.is_some_and(|since| since.elapsed() >= Wait::Stays.time()) {
                break Outcome::Opened;
            }
            let passed = started.elapsed();
            if since.is_none() && passed >= Wait::Drawn.time() || passed >= Wait::Longest.time() {
                break if titles.is_empty() {
                    Outcome::NoWindow
                } else {
                    Outcome::Ended
                };
            }
            thread::sleep(Duration::from_secs(1));
        };
        Ok(Seen::new(outcome, Vec::new()).with(titles, None, None))
    }

    fn new_windows(&self, before: &[Own]) -> Result<Vec<Own>, Failure> {
        let is_new = |own: &Own| !before.iter().any(|old| old.process() == own.process());
        Ok(self.guest.windows()?.into_iter().filter(is_new).collect())
    }

    /// Ends what an app left on the screen.
    fn clear(&self, before: &[Own]) -> Result<(), Failure> {
        for own in self.new_windows(before)? {
            self.guest.end(&own);
        }
        Ok(())
    }
}
