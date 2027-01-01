//! A system's files as a folder here (docs/router.md#files). A unit of the
//! person's holds it, so that it is let go of before the system sleeps.

use std::{
    env,
    fs::{self, DirBuilder},
    io,
    os::unix::{fs::DirBuilderExt as _, fs::MetadataExt as _, process::CommandExt as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use app_windows_files::Client;
use losos_words::t;

use crate::{places::Places, system::System};

/// The folder of a system whose files are inside its machine.
#[derive(Clone, Debug)]
pub struct Mount {
    system: System,
    folder: PathBuf,
}

impl Mount {
    pub fn of(system: System, places: &Places) -> Self {
        Self {
            system,
            folder: places.systems().join(system.name()),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// How long a system may take to start: without KVM, many minutes.
    const fn patience() -> Duration {
        Duration::from_mins(15)
    }

    pub fn unit(system: System) -> String {
        format!("losos-router-files@{}.service", system.key())
    }

    /// Whether it is there, told without touching it: a system that hangs
    /// would hang whoever looks into its folder.
    pub fn is_on(&self) -> bool {
        let mounts = fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        Self::is_in(&mounts, &self.folder)
    }

    fn is_in(mounts: &str, folder: &Path) -> bool {
        // The kernel writes a space in a path as `\040`.
        let folder = folder.to_string_lossy().replace(' ', "\\040");
        let mut lines = mounts.lines().map(|line| line.split(' ').nth(1));
        lines.any(|path| path == Some(&folder))
    }

    /// Starts the system if need be, and waits until its files are there.
    pub fn turn_on(&self) -> Result<(), String> {
        if self.is_on() {
            return Ok(());
        }
        let unit = Self::unit(self.system);
        let _ = Self::systemctl(&["reset-failed", &unit]);
        Self::systemctl(&["start", "--no-block", &unit])?;
        let began = Instant::now();
        while !self.is_on() {
            thread::sleep(Duration::from_millis(200));
            // It was only just asked to start, so give it a moment.
            let is_early = began.elapsed() < Duration::from_secs(2);
            if !is_early && Self::systemctl(&["is-active", &unit]).is_err() {
                return Err(t!(
                    "The files of %{name} did not open",
                    name = self.system.name()
                ));
            }
            if began.elapsed() > Self::patience() {
                return Err(t!("%{name} did not start", name = self.system.name()));
            }
        }
        Ok(())
    }

    fn systemctl(words: &[&str]) -> Result<(), String> {
        let ran = Command::new("systemctl")
            .args(["--user", "--quiet"])
            .args(words)
            .stdin(Stdio::null())
            .output()
            .map_err(|why| format!("systemctl: {why}"))?;
        if ran.status.success() {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&ran.stderr).trim().to_owned())
    }

    /// Takes away a folder whose sshfs has ended in the middle: it would hang
    /// or fail whoever looks into it.
    pub fn release(&self) {
        if !self.is_on() {
            return;
        }
        let ended = Command::new("fusermount3")
            .arg("-uz")
            .arg(&self.folder)
            .status();
        if !ended.is_ok_and(|status| status.success()) {
            eprintln!("losos-router: {} is still there", self.folder.display());
        }
    }

    /// What the unit runs: becomes sshfs, which starts the system.
    pub fn hold(&self) -> String {
        self.release();
        let failed = |why: io::Error| format!("{}: {why}", self.folder.display());
        let router = match env::current_exe() {
            Ok(router) => router,
            Err(why) => return failed(why),
        };
        let link = format!("{} link {}", router.display(), self.system.key());
        let made = DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.folder);
        let owner = match made.and_then(|()| fs::metadata(&self.folder)) {
            Ok(folder) => folder,
            Err(why) => return failed(why),
        };
        let why = Command::new("sshfs")
            .arg("-f")
            .arg("-o")
            .arg(format!("ssh_command={link}"))
            .args(["-o", &self.options(owner.uid(), owner.gid())])
            .arg("system:/")
            .arg(&self.folder)
            .exec();
        failed(why)
    }

    /// Nothing in there runs here or leads here: a link that a system made
    /// would name one of this PC's own files. Files are asked about again
    /// after a second, as the system's programs change them too.
    fn options(&self, user: u32, group: u32) -> String {
        format!(
            "reconnect,noexec,nosuid,nodev,nosymfollow,uid={user},gid={group},dcache_timeout=1,\
             attr_timeout=1,entry_timeout=1,fsname=losos-{},subtype=losos-system",
            self.system.key()
        )
    }

    /// The person's home folder in the system, as a folder here. The system's
    /// file server is what knows it.
    pub fn home(&self) -> Result<PathBuf, String> {
        let failed = |why: io::Error| format!("{}: {why}", self.system.name());
        let mut server = Command::new(self.system.command())
            .arg("files")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let home = match (server.stdout.take(), server.stdin.take()) {
            (Some(from), Some(to)) => Client::new(from, to).home(),
            _ => Err(io::ErrorKind::BrokenPipe.into()),
        };
        let _ = server.wait();
        Ok(self.path_here(&home.map_err(failed)?))
    }

    /// What a file from here is called there: Windows takes no such signs.
    pub fn name_there(file: &Path) -> String {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        name.replace(['<', '>', ':', '"', '\\', '|', '?', '*'], "_")
    }

    /// The path in the system of a file below the folder.
    pub fn path_there(&self, file: &Path) -> Option<String> {
        let inner = file.strip_prefix(&self.folder).ok()?.to_str()?;
        Some(match self.system {
            System::Windows => inner.replace('/', "\\"),
            _ => format!("/{inner}"),
        })
    }

    /// Where a path of the system's, as its file server writes it, is here.
    pub fn path_here(&self, there: &str) -> PathBuf {
        self.folder.join(there.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests;
