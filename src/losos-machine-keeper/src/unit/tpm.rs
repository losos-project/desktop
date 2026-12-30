//! A machine's TPM: a program with a unit of its own, and its state where
//! libvirt kept it.

use std::{
    fs, io,
    os::unix::fs::{MetadataExt, lchown, symlink},
    path::{Path, PathBuf},
};

use crate::{Error, Result, definition::Definition, host::Tool, unit::Unit};

impl Unit {
    const TPM_LINKS: &'static str = "/run/losos-machine-tpm-state";

    fn tpm_link(&self) -> PathBuf {
        Path::new(Unit::TPM_LINKS).join(self.name.instance())
    }

    /// Where libvirt kept the state of the TPM of the machine `uuid`.
    pub(crate) fn tpm_state(uuid: &str) -> Result<PathBuf> {
        let plain = |b: u8| b.is_ascii_hexdigit() || b == b'-';
        if uuid.len() != 36 || !uuid.bytes().all(plain) {
            return Err(Error::Name(uuid.to_owned()));
        }
        Ok(Path::new("/var/lib/libvirt/swtpm").join(uuid))
    }

    /// The socket its TPM listens at.
    pub(crate) fn tpm(&self) -> String {
        format!("/run/losos-machine-tpm/{}/tpm.sock", self.name.instance())
    }

    /// Starts its TPM, whose unit finds its state by a link: systemd puts
    /// the state in the unit's sight before anything of the unit runs.
    pub(crate) fn start_tpm(&self, uuid: Option<&str>) -> Result<()> {
        let state = Unit::tpm_state(uuid.unwrap_or_default())?.join("tpm2");
        fs::create_dir_all(&state).map_err(Error::file(state.display()))?;
        let way = Path::new(Unit::TPM_LINKS);
        fs::create_dir_all(way).map_err(Error::file(way.display()))?;
        let link = self.tpm_link();
        match fs::remove_file(&link) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(Error::File(link.display().to_string(), error));
            }
            _ => {}
        }
        symlink(&state, &link).map_err(Error::file(link.display()))?;
        // Not the one from before, should it be on its way out still.
        Tool::run("systemctl", &["restart", &self.name.tpm_unit()]).map(drop)
    }

    /// Gives its TPM's account, which its unit's folder belongs to, the state.
    ///
    /// # Errors
    /// The machine has no UUID, or the state could not be given.
    pub fn prepare_tpm(&self) -> Result<()> {
        let machine = Definition::read(&self.store.read(&self.name)?)?;
        let uuid = machine.uuid.unwrap_or_default();
        let state = Unit::tpm_state(&uuid)?.join("tpm2");
        let run = Path::new("/run/losos-machine-tpm").join(self.name.instance());
        let user = fs::metadata(&run)
            .map_err(Error::file(run.display()))?
            .uid();
        Unit::give_tpm(&state, user)
    }

    /// Has its TPM end after it. Nothing here may wait for that: the TPM's
    /// unit ends once the machine's has, which waits for this.
    pub(crate) fn end_tpm(&self) {
        Tool::attempt("systemctl", &["stop", "--no-block", &self.name.tpm_unit()]);
    }

    /// Gives its TPM's state back once that has ended: another program gets
    /// that account next, and a LosOS from before looks for the state as
    /// libvirt left it, the account `tss`'s.
    ///
    /// # Errors
    /// The state could not be given.
    pub fn tpm_ended(&self) -> Result<()> {
        let link = self.tpm_link();
        let state = fs::read_link(&link).map_err(Error::file(link.display()))?;
        let accounts = fs::read_to_string("/etc/passwd").unwrap_or_default();
        let tss = accounts.lines().find_map(|line| {
            let mut fields = line.strip_prefix("tss:")?.split(':');
            fields.nth(1)?.parse().ok()
        });
        Unit::give_tpm(&state, tss.unwrap_or(0))
    }

    fn give_tpm(state: &Path, user: u32) -> Result<()> {
        let what = || Error::file(state.display());
        lchown(state, Some(user), None).map_err(what())?;
        for entry in fs::read_dir(state).map_err(what())? {
            let entry = entry.map_err(what())?;
            lchown(entry.path(), Some(user), None).map_err(what())?;
        }
        Ok(())
    }
}
