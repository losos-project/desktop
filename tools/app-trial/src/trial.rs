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
    app::{App, Apps},
    hardened::Hardened,
    kit::Kit,
    result::{Trial, Verdict},
    seen::{Opening, Seen},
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

    /// One thread downloads, while each account opens what is there.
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
            for opener in openers {
                opener.join().map_err(|_| "a thread failed")??;
            }
            Ok(())
        })
    }

    fn install(&self, id: &str) -> Result<App, Failure> {
        let app = self.apps.install(id)?;
        self.hardened.add_missing(&self.apps.folder, &self.kit)?;
        Ok(app)
    }

    fn open_next(
        &self,
        account: &Account,
        next: &Mutex<mpsc::Receiver<Next>>,
    ) -> Result<(), Failure> {
        loop {
            let one = next.lock().map_err(|_| "a thread failed")?.recv();
            let Ok((id, app, install_seconds)) = one else {
                return Ok(());
            };
            let trial = match app {
                Ok(app) => {
                    let trial = self.judge(account, app, install_seconds)?;
                    self.apps.remove(id)?;
                    trial
                }
                Err(failure) => Trial {
                    app: App {
                        id: id.to_owned(),
                        ..App::default()
                    },
                    verdict: Verdict::NotInstalled(failure.to_string()),
                    wavers: false,
                    install_seconds,
                    openings: Vec::new(),
                },
            };
            println!(
                "{id}: {:?}, {} s to install, {} s to open {} times",
                trial.verdict,
                trial.install_seconds,
                trial.seconds(),
                trial.openings.len()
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
            openings.push(self.open(account, &app.id, way, openings.len())?);
            Ok(openings.last().is_some_and(|last| last.seen.opened()))
        };
        let first = opens(Way::Ours)?;
        let verdict = if first {
            Verdict::Works
        } else if opens(Way::Stock)? {
            let again = opens(Way::Ours)?;
            if again {
                Verdict::Works
            } else {
                let mut parts = Vec::new();
                for part in Part::all() {
                    if opens(Way::Without(part))? {
                        parts.push(part);
                    }
                }
                Verdict::Ours(parts)
            }
        } else {
            Verdict::Untested
        };
        Ok(Trial {
            wavers: !first && verdict == Verdict::Works,
            app,
            verdict,
            install_seconds: install,
            openings,
        })
    }

    fn open(&self, account: &Account, id: &str, way: Way, n: usize) -> Result<Opening, Failure> {
        let started = Instant::now();
        let out = self.out.join(id).join(format!("{n}-{}", way.name()));
        fs::create_dir_all(&out)?;
        account.own(&out)?;
        account.clear()?;
        let log = fs::File::create(out.join("session.log"))?;
        let mut session = account
            .session(way, self.hardened.folder(), &self.apps.folder, &self.kit)?
            .args(["session", id])
            .arg(&out)
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(log)
            .spawn()?;
        // It ends itself in 70 seconds at the latest.
        while session.try_wait()?.is_none() && started.elapsed() < Duration::from_secs(120) {
            thread::sleep(Duration::from_millis(100));
        }
        account.clear()?;
        session.wait()?;
        let seen = fs::read(out.join("seen.json"))
            .map_err(Failure::from)
            .and_then(|json| Ok(serde_json::from_slice(&json)?))
            .unwrap_or_else(|failure| Seen::broken(format!("no result: {failure}")));
        Ok(Opening {
            way,
            seconds: started.elapsed().as_secs(),
            seen,
        })
    }
}
