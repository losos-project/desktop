//! Which systems run now, and which are being set up.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use app_support_common::{cgroup::Cgroup, tool::Tool};

use crate::system::{Place, System};

/// What systemd and Podman say of them.
#[derive(Debug, Default)]
pub struct Running {
    systems: HashMap<System, Cgroup>,
    setups: HashSet<System>,
}

impl Running {
    pub fn now() -> Self {
        let units = Self::units();
        let mut running = Self::default();
        for system in System::all() {
            let setup = system.setup();
            if setup.is_some_and(|unit| units.contains_key(&unit)) {
                running.setups.insert(system);
            }
            let cgroup = match system.place() {
                Place::Unit(unit) => units.get(&unit).cloned().flatten(),
                Place::Container(name) => Self::container(system, name),
            };
            if let Some(cgroup) = cgroup {
                running.systems.insert(system, cgroup);
            }
        }
        running
    }

    pub fn cgroup(&self, system: System) -> Option<&Cgroup> {
        self.systems.get(&system)
    }

    pub fn is_set_up_now(&self, system: System) -> bool {
        self.setups.contains(&system)
    }

    /// The units among theirs that are active, and what each is in.
    fn units() -> HashMap<String, Option<Cgroup>> {
        let theirs = System::all().into_iter().flat_map(|system| {
            let place = match system.place() {
                Place::Unit(unit) => Some(unit),
                Place::Container(_) => None,
            };
            place.into_iter().chain(system.setup())
        });
        let show = ["--user", "show", "--property=Id,ActiveState,ControlGroup"];
        let args = show.into_iter().map(str::to_owned).chain(theirs);
        let said = Tool::new("systemctl", args).read();
        Self::parse(&said.unwrap_or_default())
    }

    /// What `systemctl show` prints: a paragraph for each unit.
    fn parse(said: &str) -> HashMap<String, Option<Cgroup>> {
        said.split("\n\n")
            .filter_map(|unit| {
                let property = |name: &str| {
                    unit.lines()
                        .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
                };
                let group = property("ControlGroup").and_then(Cgroup::named);
                (property("ActiveState")? == "active")
                    .then_some((property("Id")?.to_owned(), group))
            })
            .collect()
    }

    /// Podman is asked only by a person who has the system.
    fn container(system: System, name: &str) -> Option<Cgroup> {
        if !Self::data().join(system.command()).exists() {
            return None;
        }
        let format = "{{.State.Status}} {{.State.CgroupPath}}";
        let said = Tool::new("podman", ["inspect", "--format", format, "--", name]).read()?;
        Cgroup::named(said.strip_prefix("running ")?)
    }

    fn data() -> PathBuf {
        std::env::var_os("XDG_DATA_HOME").map_or_else(
            || Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".local/share"),
            PathBuf::from,
        )
    }
}

#[cfg(test)]
mod tests;
