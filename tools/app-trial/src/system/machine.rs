//! What is done with a machine, all of it as a person does it: by the
//! desktop's command for the system.

use std::{
    env, fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::System;
use crate::{Failure, kit::Kit, program::Program, seen::Seen, session::Watch};

pub struct Machine {
    system: System,
    kit: Kit,
    /// Where the desktop has its entries.
    entries: PathBuf,
}

impl Machine {
    /// The entry in the machine that opens an app without LosOS.
    const fn plain() -> &'static str {
        "losos-app-trial"
    }

    /// One that is set up.
    pub fn of(system: System, kit: &Path) -> Result<Self, Failure> {
        let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        let home = env::var_os("HOME").map(|home| Path::new(&home).join(".local/share"));
        let data = data.or(home).ok_or("there is no home folder")?;
        let machine = Self {
            system,
            kit: Kit::at(kit)?,
            entries: data.join("applications"),
        };
        machine.prepare()?;
        Ok(machine)
    }

    pub const fn system(&self) -> System {
        self.system
    }

    pub fn command(&self) -> String {
        format!("{}-app-support", self.system.name())
    }

    pub fn install(&self, package: &Path) -> Result<(), Failure> {
        Program::output(Command::new(self.command()).arg("install").arg(package))?;
        Ok(())
    }

    /// The apps that the desktop lists.
    pub fn apps(&self) -> Result<Vec<String>, Failure> {
        let mut apps = Vec::new();
        for file in fs::read_dir(&self.entries)? {
            let name = file?.file_name();
            let name = name.to_string_lossy();
            let id = name.strip_prefix(self.system.name());
            let id = id.and_then(|id| id.strip_prefix('.')?.strip_suffix(".desktop"));
            apps.extend(id.map(str::to_owned));
        }
        apps.sort_unstable();
        Ok(apps)
    }

    /// Puts what opens an app without LosOS into the machine.
    fn prepare(&self) -> Result<(), Failure> {
        let folder = env::temp_dir().join(format!("app-trial-{}", self.system.name()));
        fs::create_dir_all(&folder)?;
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=App trial\nExec=sh {}/plain.sh\n",
            "/home/user/trial"
        );
        fs::write(folder.join("entry"), entry)?;
        fs::write(folder.join("plain.sh"), include_str!("plain.sh"))?;
        self.copy(&format!(
            "-mkdir trial\n-mkdir .local\n-mkdir .local/share\n-mkdir .local/share/applications\n\
             put {folder}/entry .local/share/applications/{}.desktop\n\
             put {folder}/plain.sh trial/plain.sh\n\
             put {} trial/app-trial\nchmod 755 trial/app-trial\n",
            Self::plain(),
            env::current_exe()?.display(),
            folder = folder.display(),
        ))
    }

    /// Opens an app on a small desktop inside the machine, and says what it had
    /// printed before, when LosOS opened it.
    pub fn open_plainly(&self, app: &str, out: &Path) -> Result<(Seen, Vec<String>), Failure> {
        fs::create_dir_all(out)?;
        let kit = self.kit.path("");
        let order = format!("app='{app}'\nkit='{}'\n", kit.display());
        fs::write(out.join("order"), order)?;
        self.copy(&format!("put {}/order trial/order\n", out.display()))?;
        // It ends itself after 90 seconds at the latest.
        let command = self.command();
        Program::output(Command::new("timeout").args(["150", &command, "open", Self::plain()]))?;
        self.copy(&format!("get trial/out/* {}/\n", out.display()))?;
        let seen = serde_json::from_slice(&fs::read(out.join("seen.json"))?)?;
        Ok((seen, Watch::end_of(&fs::read(out.join("journal"))?)))
    }

    /// Does what `batch` says with the machine's files, as sftp's own text.
    fn copy(&self, batch: &str) -> Result<(), Failure> {
        let files = format!("{} files", self.command());
        let mut sftp = Command::new("sftp")
            .args(["-q", "-b", "-", "-D", &files])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        let mut input = sftp.stdin.take().ok_or("sftp takes no orders")?;
        input.write_all(batch.as_bytes())?;
        drop(input);
        let ended = sftp.wait()?;
        ended
            .success()
            .then_some(())
            .ok_or_else(|| format!("copying files of {} failed", self.system.name()).into())
    }
}
