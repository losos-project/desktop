//! A document that is open in a system that cannot see it here: a copy is
//! put there, and brought back each time it is saved.

use std::{
    fs,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    io,
    path::{Path, PathBuf},
    process::Child,
    thread,
    time::Duration,
};

use losos_words::t;

use crate::{
    copy::{Copy, Seen},
    lock::Lock,
    mount::Mount,
    notice::Notice,
    places::Places,
    system::System,
};

/// The document under way.
#[derive(Debug)]
pub struct Carry {
    copy: Copy,
    system: System,
    mount: Mount,
    lock: Lock,
}

/// A document's place in a system.
#[derive(Debug)]
pub enum Put {
    Carried(Carry),
    /// Another Router carries it, and it is there already.
    There(PathBuf),
}

impl Carry {
    /// How often the copy is looked at.
    const fn pause() -> Duration {
        Duration::from_secs(1)
    }

    /// Puts `file` into the system, which is on.
    pub fn put(file: &Path, system: System, places: &Places) -> Result<Put, String> {
        let mount = Mount::of(system, places);
        mount.turn_on()?;
        let mut hasher = DefaultHasher::new();
        file.hash(&mut hasher);
        let number = format!("{:016x}", hasher.finish());
        let name = Mount::name_there(file);
        let folder = mount.home()?.join(".losos-router").join(&number);
        let there = folder.join(name);
        let failed = |why: io::Error| format!("{}: {why}", system.name());

        let Some(lock) = Lock::take(system, &number, places).map_err(failed)? else {
            return Ok(Put::There(there));
        };
        fs::create_dir_all(&folder).map_err(failed)?;
        let copy = Copy::put(file, &there).map_err(failed)?;
        Ok(Put::Carried(Self {
            copy,
            system,
            mount,
            lock,
        }))
    }

    pub fn there(&self) -> &Path {
        self.copy.there()
    }

    /// Brings back what is saved until `app` ends, and then what it saved
    /// last. An app whose end nobody hears of here is waited for until the
    /// person signs out.
    pub fn keep(mut self, mut app: Child) -> Result<(), String> {
        loop {
            thread::sleep(Self::pause());
            let ended = app.try_wait().map_err(|why| why.to_string())?;
            if ended.is_some_and(|how| !how.success()) {
                return Err(t!(
                    "%{name} did not open the app",
                    name = self.system.name()
                ));
            }
            let has_ended = ended.is_some();
            // The system sleeps or is off. Its files are only asked for
            // again once it runs, as asking would wake it.
            if !self.mount.is_on() {
                if self.system.is_running() {
                    let _ = self.mount.turn_on();
                } else if has_ended && self.system.waits_for_apps() {
                    return Ok(());
                }
                thread::sleep(Self::pause() * 4);
                continue;
            }
            let is_changing = self.look();
            if has_ended && self.system.waits_for_apps() && !is_changing {
                self.leave();
                return Ok(());
            }
        }
    }

    /// Whether the document is being saved right now.
    fn look(&mut self) -> bool {
        let system = self.system.name();
        let seen = self.copy.look(system);
        if !matches!(seen, Ok(Seen::Same)) {
            self.lock.touch();
        }
        let name = |path: &Path| {
            let name = path.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        match seen {
            Ok(Seen::Same | Seen::Brought) => false,
            Ok(Seen::Changing) => self.copy.there().exists(),
            Ok(Seen::BroughtBeside(beside)) => {
                let title = t!("Saved as “%{name}”", name = name(&beside));
                let text = t!(
                    "The original was changed while the document was open in %{system}, so both \
                     are kept.",
                    system
                );
                Notice::new(&title, &text).show();
                false
            }
            Err(why) => {
                let title = t!(
                    "“%{name}” could not be saved here",
                    name = name(self.copy.here())
                );
                let text = t!("What you saved is still in %{system}. %{why}", system, why);
                Notice::new(&title, &text).show();
                // One notification is enough for one change.
                thread::sleep(Duration::from_secs(30));
                true
            }
        }
    }

    /// Removes the copy, which is the same as the original.
    fn leave(&self) {
        if let Some(folder) = self.copy.there().parent() {
            let _ = fs::remove_dir_all(folder);
        }
    }
}
