//! An app that the desktop opens before anyone has asked for it.

use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use miette::{Context, IntoDiagnostic, Result, bail};
use rustix::process::{Pid, Signal, kill_process};

use crate::instance::Instance;
use crate::names::AppId;
use crate::nearby::Nearby;
use crate::person::Person;
use crate::port::Port;

/// Holds the app's network until the desktop shows the app. What an app
/// does by itself is of no use to anyone who has not opened it, and tells
/// the servers it asks that the person is there. Held is `pasta`, which
/// everything the machine sends goes through, so what the app sent waits.
///
/// The desktop connects to [`Person::waiting`] when it shows the app. It
/// also freezes all of this once the app has drawn, which is its own affair.
#[derive(Debug)]
pub struct Hold {
    pasta: PathBuf,
    start: UnixListener,
    shown: UnixListener,
    waiting: PathBuf,
}

impl Hold {
    /// Listens for the machine and for the desktop.
    pub fn new(person: &Person, app: &AppId, instance: &Instance) -> Result<Self> {
        let waiting = person.waiting(app);
        if let Some(folder) = waiting.parent() {
            std::fs::create_dir_all(folder).into_diagnostic()?;
        }
        // One that was killed left it.
        let _ = std::fs::remove_file(&waiting);
        let listen = |path: &Path| {
            UnixListener::bind(path)
                .into_diagnostic()
                .wrap_err_with(|| format!("listening at {}", path.display()))
        };
        Ok(Self {
            pasta: instance.pasta(),
            start: listen(&instance.socket(Port::Start))?,
            shown: listen(&waiting)?,
            waiting,
        })
    }

    /// Where `pasta` is to leave its process number.
    pub fn pasta(&self) -> &Path {
        &self.pasta
    }

    /// Has the app start once its network is held, if it has one, and lets
    /// that go when the desktop shows the app or this is dropped. What the
    /// app looks for on the local network is found from then on, too.
    pub fn keep(self, network: bool, nearby: Option<Nearby>) -> Kept {
        let kept = Kept {
            pasta: self.pasta.clone(),
            waiting: self.waiting.clone(),
        };
        thread::spawn(move || {
            if let Err(error) = self.serve(network, nearby) {
                tracing::warn!(%error, "the app does not start, for its network is not held");
            }
        });
        kept
    }

    fn serve(self, network: bool, nearby: Option<Nearby>) -> Result<()> {
        let pasta = if network { Some(self.stop()?) } else { None };
        // The machine reads its end.
        drop(self.start.accept().into_diagnostic()?);
        self.shown.accept().into_diagnostic()?;
        let _ = std::fs::remove_file(&self.waiting);
        if let Some(pasta) = pasta {
            kill_process(pasta, Signal::CONT).into_diagnostic()?;
        }
        if let Some(nearby) = nearby {
            nearby.answer();
        }
        Ok(())
    }

    /// Stops `pasta` as soon as it runs, long before the machine's kernel
    /// has started, and sees that it did.
    fn stop(&self) -> Result<Pid> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(20) {
            if let Some(pasta) = Pasta::at(&self.pasta) {
                kill_process(pasta.0, Signal::STOP).into_diagnostic()?;
                if pasta.is_stopped() {
                    return Ok(pasta.0);
                }
            }
            thread::sleep(Duration::from_millis(2));
        }
        bail!("pasta did not stop");
    }
}

/// `pasta`, by the number it left.
struct Pasta(Pid);

impl Pasta {
    fn at(path: &Path) -> Option<Self> {
        let number = std::fs::read_to_string(path).ok()?;
        let pasta = Self(Pid::from_raw(number.trim().parse().ok()?)?);
        // `12 (passt.avx2) S ...`: it runs the program its own name is a link
        // to. The number may be another's by now.
        let (name, _) = pasta.status()?;
        let own = ["passt", "pasta"].iter().any(|own| name.starts_with(own));
        own.then_some(pasta)
    }

    fn is_stopped(&self) -> bool {
        self.status().is_some_and(|(_, state)| state == 'T')
    }

    fn status(&self) -> Option<(String, char)> {
        let path = format!("/proc/{}/stat", self.0.as_raw_nonzero());
        let status = std::fs::read_to_string(path).ok()?;
        let (name, rest) = status.split_once('(')?.1.rsplit_once(") ")?;
        Some((name.to_owned(), rest.chars().next()?))
    }
}

/// A [`Hold`] at work. Stopped, `pasta` would not notice that its machine
/// is gone.
#[derive(Debug)]
pub struct Kept {
    pasta: PathBuf,
    waiting: PathBuf,
}

impl Kept {
    /// What the drop does, for a launcher that was killed.
    pub fn left_by(person: &Person, app: &AppId, launcher: u32) {
        drop(Self {
            pasta: Instance::pasta_of(person, launcher),
            waiting: person.waiting(app),
        });
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.waiting);
        if let Some(pasta) = Pasta::at(&self.pasta) {
            let _ = kill_process(pasta.0, Signal::CONT);
        }
    }
}

#[cfg(test)]
mod tests;
