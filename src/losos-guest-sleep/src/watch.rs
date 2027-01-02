//! Looking after all the systems.

use std::{collections::HashMap, thread, time::Duration};

use app_support_common::tool::Tool;

use crate::{
    focus::Focus,
    load::Load,
    rest::Rest,
    running::Running,
    system::{System, Way},
};

/// Since when each system that is awake has not been used.
#[derive(Debug, Default)]
pub struct Watch(HashMap<System, Load>);

impl Watch {
    /// How long a system that nobody uses stays awake. That is a minute while
    /// a game or a fullscreen window wants the memory, for one that is back
    /// in a moment.
    const fn patience(way: Way, focused: bool) -> Duration {
        match way {
            Way::Freeze if focused => Duration::from_mins(1),
            _ => Duration::from_mins(5),
        }
    }

    /// How often this looks.
    const fn pause() -> Duration {
        Duration::from_secs(30)
    }

    pub fn run(mut self) -> ! {
        loop {
            let running = Running::now();
            let focused = Focus::here().is_on();
            for system in System::all() {
                self.look_after(system, &running, focused);
            }
            thread::sleep(Self::pause());
        }
    }

    fn look_after(&mut self, system: System, running: &Running, focused: bool) {
        let awake = running
            .cgroup(system)
            .filter(|_| !system.sleep().is_asleep());
        let Some(cgroup) = awake else {
            self.0.remove(&system);
            return;
        };
        let used = running.is_set_up_now(system) || Self::is_used(system);
        let unused_since = self.0.get(&system).copied().filter(|_| !used);
        let Some(earlier) = unused_since else {
            self.0.insert(system, Load::of(cgroup));
            return;
        };
        // It may have been used until just before `earlier`'s next look.
        if earlier.age() < Self::patience(system.way(), focused) + Self::pause() {
            return;
        }
        let now = Load::of(cgroup);
        self.0.insert(system, now);
        if !now.is_idle_since(&earlier) {
            let key = system.key();
            eprintln!("{key} is not used, but works: {}", now.since(&earlier));
        } else if let Err(why) = Rest::of(system, cgroup.clone()).begin() {
            eprintln!("{why}");
        }
    }

    /// Whether an app of it, its screen or an installation is open here, or
    /// its files are.
    fn is_used(system: System) -> bool {
        let busy = Tool::new("losos-router", ["busy", system.key()]);
        system.sleep().unused().is_none() || busy.run().is_ok()
    }
}

#[cfg(test)]
mod tests;
