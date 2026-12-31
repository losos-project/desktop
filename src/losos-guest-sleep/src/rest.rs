//! Putting one system to sleep.

use std::{
    io, thread,
    time::{Duration, Instant},
};

use app_support_common::{cgroup::Cgroup, sleep::Hold, tool::Tool};

use crate::{
    swap::Swap,
    system::{System, Way},
};

/// A system that nobody uses.
#[derive(Clone, Debug)]
pub struct Rest {
    system: System,
    cgroup: Cgroup,
}

impl Rest {
    pub const fn of(system: System, cgroup: Cgroup) -> Self {
        Self { system, cgroup }
    }

    /// How much is pushed out at once.
    const fn step() -> u64 {
        256 << 20
    }

    /// Puts it to sleep, unless it is wanted again. One that cannot be
    /// frozen here is stopped.
    pub fn begin(self) -> Result<(), String> {
        let Some(unused) = self.system.sleep().unused() else {
            return Ok(());
        };
        // Its files in Files, which would wait for it.
        let files = format!("losos-router-files@{}.service", self.system.key());
        let _ = Tool::new("systemctl", ["--user", "stop", &files]).run();
        let memory = self.cgroup.memory().unwrap_or(u64::MAX);
        match self.system.way() {
            Way::Freeze if Swap::now().takes(memory) => {
                let key = self.system.key();
                let asleep = self.freeze(&unused, memory);
                asleep.map_err(|why| format!("{key} stays awake: {why}"))
            }
            _ => {
                self.stop(unused);
                Ok(())
            }
        }
    }

    fn freeze(self, unused: &Hold, memory: u64) -> io::Result<()> {
        let key = self.system.key();
        self.system.sleep().fall_asleep(unused, &self.cgroup)?;
        eprintln!("{key} sleeps; its {} MB go to swap", memory / 1_000_000);
        // Up to minutes, in which the other systems are looked after too.
        thread::spawn(move || self.push_out());
        Ok(())
    }

    /// Whoever wants the system meanwhile waits for it to be off, and starts
    /// it again.
    fn stop(self, unused: Hold) {
        eprintln!("{} is not used, and stops", self.system.key());
        thread::spawn(move || {
            let stopped = Tool::new(&self.system.command(), ["stop"]).run();
            if let Err(why) = stopped {
                eprintln!("{} did not stop: {why}", self.system.key());
            }
            drop(unused);
        });
    }

    /// Pushes its memory out for as long as it sleeps. That is a third of
    /// the time at most: systemd-oomd ends programs of a session that waits
    /// for memory half of the time.
    fn push_out(&self) {
        let sleep = self.system.sleep();
        let mut refused = 0;
        while refused < 5
            && sleep.is_asleep()
            && self
                .cgroup
                .memory()
                .is_some_and(|left| left > Self::step() / 4)
        {
            let began = Instant::now();
            if self.cgroup.push_out(Self::step()).is_err() {
                refused += 1;
            }
            thread::sleep(began.elapsed() * 2 + Duration::from_millis(10));
        }
        let left = self.cgroup.memory().unwrap_or_default() / 1_000_000;
        eprintln!("{} has {left} MB in memory", self.system.key());
    }
}
