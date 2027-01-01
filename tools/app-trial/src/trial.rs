//! Which ways an app is opened, and in what order.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use crate::{
    Failure,
    account::Account,
    app::App,
    apps::Apps,
    hardened::Hardened,
    kernel::Kernel,
    kit::Kit,
    result::{Trial, Verdict},
    seen::{Opening, Outcome, Seen},
    way::{Part, Way},
};

/// An app whose turn it is, and how long it took to install.
type Next<'a> = (&'a str, Result<App, Failure>, u64);

/// Everything the openings share.
#[derive(Debug)]
pub struct Stage {
    kit: Kit,
    apps: Apps,
    hardened: Hardened,
    out: PathBuf,
}

impl Stage {
    pub fn set(kit: &Path, work: &Path, out: &Path) -> Result<Self, Failure> {
        let kit = Kit::at(kit)?;
        fs::create_dir_all(work)?;
        fs::create_dir_all(out)?;
        let work = work.canonicalize()?;
        Ok(Self {
            apps: Apps::at(work.join("apps"), &kit)?,
            hardened: Hardened::at(work.join("hardened"), &kit)?,
            out: out.canonicalize()?,
            kit,
        })
    }

    /// One thread downloads, while each account opens what is there. Fails
    /// when none opens, on stock Flatpak either: this computer lacks something
    /// then, and no app is to be blamed for it.
    pub fn open_all(&self, ids: &[&str], accounts: usize) -> Result<(), Failure> {
        let accounts = (0..accounts).map(Account::number);
        let accounts: Vec<Account> = accounts.collect::<Result<_, _>>()?;
        let (ready, next) = mpsc::sync_channel(1);
        let next = Mutex::new(next);
        thread::scope(|scope| {
            let openers: Vec<_> = accounts
                .iter()
                .map(|account| scope.spawn(|| self.open_next(account, &next)))
                .collect();
            for id in ids {
                let started = Instant::now();
                let app = self.install(id);
                if ready.send((*id, app, started.elapsed().as_secs())).is_err() {
                    break;
                }
            }
            drop(ready);
            let mut opened = 0;
            for opener in openers {
                opened += opener.join().map_err(|_| "a thread failed")??;
            }
            if opened == 0 {
                return Err("no app opens here, as LosOS opens it or on stock Flatpak".into());
            }
            Ok(())
        })
    }

    fn install(&self, id: &str) -> Result<App, Failure> {
        let app = self.apps.install(id)?;
        self.hardened.add_missing(self.apps.folder(), &self.kit)?;
        Ok(app)
    }

    /// Says how many of its apps opened in some way.
    fn open_next(
        &self,
        account: &Account,
        next: &Mutex<mpsc::Receiver<Next>>,
    ) -> Result<usize, Failure> {
        let mut opened = 0;
        loop {
            let one = next.lock().map_err(|_| "a thread failed")?.recv();
            let Ok((id, app, install_seconds)) = one else {
                return Ok(opened);
            };
            let trial = match app {
                Ok(app) => {
                    let trial = self.judge(account, app, install_seconds)?;
                    self.apps.remove(id)?;
                    trial
                }
                Err(failure) => {
                    let verdict = Verdict::NotInstalled(failure.to_string());
                    Trial::of(App::named(id), verdict, install_seconds, Vec::new())
                }
            };
            opened += usize::from(trial.opened());
            println!(
                "{id}: {:?}, {} s to install, {} s to open {} times",
                trial.verdict(),
                trial.install_seconds(),
                trial.seconds(),
                trial.openings()
            );
            fs::write(
                self.out.join(format!("{id}.json")),
                serde_json::to_vec_pretty(&trial)?,
            )?;
        }
    }

    /// First as LosOS opens it, and with that most apps are done. When it
    /// doesn't open, stock Flatpak says whether that is LosOS's doing, a
    /// second try whether it always is, and the parts, left out one by one,
    /// whose.
    fn judge(&self, account: &Account, app: App, install: u64) -> Result<Trial, Failure> {
        let mut openings = Vec::new();
        let mut opens = |way: Way| -> Result<bool, Failure> {
            openings.push(self.open(account, app.id(), way, openings.len())?);
            Ok(openings.last().is_some_and(|last| last.seen().opened()))
        };
        let verdict = if opens(Way::Ours)? {
            Verdict::Works
        } else if opens(Way::Stock)? {
            if opens(Way::Ours)? {
                Verdict::Works
            } else {
                let mut parts = Vec::new();
                for part in Part::all() {
                    if opens(Way::Without(part))? {
                        parts.push(part);
                    }
                }
                // Without the patch to Flatpak an app may make machine code too.
                if parts.contains(&Part::Jit) {
                    parts = vec![Part::Jit];
                }
                Verdict::Ours(parts)
            }
        } else {
            Verdict::Untested
        };
        Ok(Trial::of(app, verdict, install, openings))
    }

    fn open(&self, account: &Account, id: &str, way: Way, n: usize) -> Result<Opening, Failure> {
        let started = Instant::now();
        let out = self.out.join(id).join(format!("{n}-{}", way.name()));
        fs::create_dir_all(&out)?;
        account.own(&out)?;
        account.clear()?;
        let log = fs::File::create(out.join("session.log"))?;
        let kernel = Kernel::now(&self.kit);
        let mut session = account
            .session(way, self.hardened.folder(), self.apps.folder(), &self.kit)?
            .arg("session")
            .arg(&out)
            .args(["flatpak", "run"])
            .args(way.options())
            .arg(id)
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(log)
            .spawn()?;
        // It ends itself in 90 seconds at the latest.
        while session.try_wait()?.is_none() && started.elapsed() < Duration::from_secs(120) {
            thread::sleep(Duration::from_millis(100));
        }
        account.clear()?;
        session.wait()?;
        let seen = fs::read(out.join("seen.json"))
            .map_err(Failure::from)
            .and_then(|json| Ok(serde_json::from_slice(&json)?))
            .unwrap_or_else(|failure| Seen::broken(format!("no result: {failure}")));
        let seen = if seen.outcome() == Outcome::Ended {
            let crashes = kernel.crashes_since(&self.kit);
            let said = [seen.said(), &crashes].concat();
            seen.saying(said)
        } else {
            seen
        };
        Ok(Opening::of(way, started.elapsed().as_secs(), seen))
    }
}
