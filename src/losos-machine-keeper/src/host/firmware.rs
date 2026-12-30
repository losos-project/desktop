//! UEFI: its code, which is QEMU's, and each machine's own variables.

use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use crate::{Error, Name, Result, Wants, definition::Firmware};

/// Where firmware is.
pub struct FirmwareFiles<'a> {
    qemu: &'a Path,
}

impl FirmwareFiles<'_> {
    /// That in `folder`, QEMU's own.
    #[must_use]
    pub fn of_qemu(folder: &Path) -> FirmwareFiles<'_> {
        FirmwareFiles { qemu: folder }
    }

    /// The firmware that Windows' keys are in, which the gaming machine has.
    const fn gaming() -> &'static str {
        "/etc/losos-gaming/"
    }

    /// The code and this machine's variables, made from their template when
    /// it has none yet. None when the machine has no UEFI.
    ///
    /// # Errors
    /// There is no such firmware any more, or the variables could not be made.
    pub fn of(&self, name: &Name, firmware: &Firmware) -> Result<Option<(String, String)>> {
        let Firmware::Uefi {
            code,
            template,
            variables,
            secure,
            ..
        } = firmware
        else {
            return Ok(None);
        };
        let code = match code {
            Some(code) => self.current(code)?,
            None if *secure => self.qemu.join("edk2-x86_64-secure-code.fd"),
            None => self.qemu.join("edk2-x86_64-code.fd"),
        };
        let variables = variables
            .clone()
            .unwrap_or_else(|| FirmwareFiles::own(name));
        if !Path::new(&variables).exists() {
            let template = match template {
                Some(template) => self.current(template)?,
                None => self.qemu.join("edk2-i386-vars.fd"),
            };
            FirmwareFiles::start(&template, Path::new(&variables))?;
        }
        Ok(Some((code.display().to_string(), variables)))
    }

    /// Where the variables of the machine `name` are when nothing says.
    #[must_use]
    pub fn own(name: &Name) -> String {
        format!("{}{}_VARS.fd", Wants::variables(), name.text())
    }

    /// Today's file for one that a definition names. libvirt wrote down where
    /// QEMU was that day, and an update moves it.
    fn current(&self, file: &str) -> Result<PathBuf> {
        let path = Path::new(file);
        if file.starts_with(FirmwareFiles::gaming()) && !file.contains("..") {
            return Ok(path.to_owned());
        }
        let name = path.file_name().unwrap_or_default();
        let here = self.qemu.join(name);
        if here.is_file() {
            Ok(here)
        } else {
            Err(Error::Unsupported(format!("the firmware {file}")))
        }
    }

    fn start(template: &Path, variables: &Path) -> Result<()> {
        let what = || Error::file(variables.display());
        if let Some(folder) = variables.parent() {
            fs::create_dir_all(folder).map_err(what())?;
        }
        let new = variables.with_extension("new");
        fs::copy(template, &new).map_err(what())?;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o600)).map_err(what())?;
        fs::rename(&new, variables).map_err(what())
    }

    /// Deletes the variables of a machine that is removed.
    ///
    /// # Errors
    /// They could not be deleted.
    pub fn forget(name: &Name, firmware: &Firmware) -> Result<()> {
        let Firmware::Uefi { variables, .. } = firmware else {
            return Ok(());
        };
        let own = FirmwareFiles::own(name);
        let variables = variables.as_deref().unwrap_or(&own);
        if !Wants::is_own_variables(variables) {
            return Ok(());
        }
        match fs::remove_file(variables) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done.map_err(Error::file(variables)),
        }
    }
}
