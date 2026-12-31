//! The kernel's control group that all of a system's processes are in. It is
//! the person's own, so they may freeze it and push its memory out to swap.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// A control group.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cgroup(PathBuf);

impl Cgroup {
    /// The one at `path`, its folder in `/sys/fs/cgroup`.
    #[must_use]
    pub fn at(path: &Path) -> Self {
        Self(path.to_owned())
    }

    /// The one that systemd and Podman name `name`, from the root of all.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let inside = name.trim().strip_prefix('/')?;
        (!inside.is_empty()).then(|| Self(Path::new("/sys/fs/cgroup").join(inside)))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// What of it is frozen: the subgroup that guest-sleep.nix has systemd
    /// put a unit's main process in. What systemd starts to stop a unit is
    /// beside that, or it would be frozen as it starts, and systemd, which
    /// waits for that, with it. A container is frozen whole.
    fn body(&self) -> Self {
        let guest = self.0.join("guest");
        Self(if guest.is_dir() {
            guest
        } else {
            self.0.clone()
        })
    }

    #[must_use]
    pub fn is_there(&self) -> bool {
        self.0.join("cgroup.freeze").exists()
    }

    #[must_use]
    pub fn is_frozen(&self) -> bool {
        self.body()
            .read("cgroup.freeze")
            .is_some_and(|text| text.trim() == "1")
    }

    /// Stops all its processes where they are. What is then pushed out of
    /// memory goes to the disk, not to zswap, which would keep it in memory.
    ///
    /// # Errors
    /// If the kernel refuses.
    pub fn freeze(&self) -> io::Result<()> {
        // A kernel without zswap has nothing to go around.
        let _ = self.write("memory.zswap.max", "0");
        self.body().write("cgroup.freeze", "1")
    }

    /// Lets its processes go on.
    ///
    /// # Errors
    /// If the kernel refuses.
    pub fn thaw(&self) -> io::Result<()> {
        let _ = self.write("memory.zswap.max", "max");
        self.body().write("cgroup.freeze", "0")
    }

    /// Pushes about `bytes` of its programs' memory out to swap.
    ///
    /// # Errors
    /// If there was less of it to push out, or no room in swap.
    pub fn push_out(&self, bytes: u64) -> io::Result<()> {
        self.write("memory.reclaim", &format!("{bytes} swappiness=max"))
    }

    /// The bytes of memory that only swap can take: all but what is a copy of
    /// a file on the disk.
    #[must_use]
    pub fn memory(&self) -> Option<u64> {
        let text = self.read("memory.stat")?;
        Some(Self::count(&text, "anon")? + Self::count(&text, "shmem")?)
    }

    /// The microseconds that processors worked for it.
    #[must_use]
    pub fn worked(&self) -> Option<u64> {
        Self::count(&self.read("cpu.stat")?, "usage_usec")
    }

    /// The bytes its processes wrote to disks.
    #[must_use]
    pub fn written(&self) -> u64 {
        self.processes()
            .iter()
            .filter_map(|id| fs::read_to_string(format!("/proc/{id}/io")).ok())
            .filter_map(|text| Self::count(&text, "write_bytes:"))
            .sum()
    }

    /// Its processes, and those of the groups in it.
    fn processes(&self) -> Vec<String> {
        let own = self.read("cgroup.procs").unwrap_or_default();
        let mut all: Vec<String> = own.lines().map(str::to_owned).collect();
        let inside = fs::read_dir(&self.0).into_iter().flatten().flatten();
        for entry in inside.filter(|entry| entry.path().is_dir()) {
            all.extend(Self(entry.path()).processes());
        }
        all
    }

    /// The number after `name` in the kernel's list of names and numbers.
    fn count(text: &str, name: &str) -> Option<u64> {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
            .and_then(|number| number.trim().parse().ok())
    }

    fn read(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.0.join(file)).ok()
    }

    /// Only to what is there: this must not make a file where the group has
    /// been.
    fn write(&self, file: &str, text: &str) -> io::Result<()> {
        use std::io::Write as _;
        let mut file = fs::OpenOptions::new().write(true).open(self.0.join(file))?;
        file.write_all(text.as_bytes())
    }
}

#[cfg(test)]
mod tests;
