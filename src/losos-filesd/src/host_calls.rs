//! What the host calls for: the list of volumes, one over SFTP, and one
//! ejected.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use losos_filesd::{device_of, names, valid_name, EJECTED, MEDIA, VOLUMES};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use rustix::process::{kill_process, Pid, Signal};

use crate::{read_config, run, CONFIG};

fn volumes() -> String {
    std::fs::read_to_string(VOLUMES).unwrap_or_default()
}

pub fn list() {
    print!("{}", volumes());
}

/// Serves one volume with OpenSSH's sftp-server on stdin and stdout, which
/// losos-vm-call carries to the host's sshfs. It starts in the volume; the
/// rest of this machine is nothing but BusyBox and holds nothing of anyone's.
pub fn sftp(name: &str) -> Result<()> {
    let text = volumes();
    if !valid_name(name) || !names(&text).iter().any(|n| n == name) {
        bail!("no volume {name}");
    }
    // The daemon takes an ejected volume off the list a moment later. Served
    // until then, it could not be unmounted.
    if device_of(&text, name).is_some_and(|d| Path::new(EJECTED).join(d).exists()) {
        bail!("{name} is being ejected");
    }
    let config = read_config(CONFIG)?;
    let server = config
        .sftp_server
        .ok_or_else(|| miette!("no sftp-server in {CONFIG}"))?;
    let path: PathBuf = Path::new(MEDIA).join(name);
    let error = Command::new(server)
        .arg("-d")
        .arg(&path)
        .current_dir(&path)
        .exec();
    Err(error)
        .into_diagnostic()
        .wrap_err("cannot start sftp-server")
}

/// The sftp-servers started in the volume at `path`, which are the host's
/// connections to it.
fn serving(path: &Path) -> Vec<Pid> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Pid::from_raw(e.file_name().to_str()?.parse().ok()?))
        .filter(|pid| {
            std::fs::read_link(format!("/proc/{}/cwd", pid.as_raw_pid()))
                .is_ok_and(|cwd| cwd == path)
        })
        .collect()
}

/// Ends the host's connections to the volume at `path`, whose host side then
/// lets go of its mount, and unmounts it. Tried for two seconds: a server
/// that is ending has left the volume before the kernel closes its files.
fn release(path: &Path) -> bool {
    for _ in 0..20 {
        let serving = serving(path);
        if serving.is_empty() && run("umount", &[&path.to_string_lossy()]) {
            return true;
        }
        for pid in serving {
            let _ = kill_process(pid, Signal::TERM);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Unmounts a volume, writing out what it holds, and tells the kernel its
/// device is gone, so it can be pulled out; it stays unmounted until it is
/// plugged in again.
pub fn eject(name: &str) -> Result<()> {
    let text = volumes();
    let device = device_of(&text, name).ok_or_else(|| miette!("no volume {name}"))?;
    std::fs::write(Path::new(EJECTED).join(&device), "").into_diagnostic()?;
    let path = Path::new(MEDIA).join(name);
    if !release(&path) {
        let _ = std::fs::remove_file(Path::new(EJECTED).join(&device));
        bail!("{name} is in use");
    }
    let _ = std::fs::remove_dir(&path);
    // A share is let go of until the machine next starts.
    if device.starts_with("share:") {
        return Ok(());
    }
    // The whole disk a partition is on: its parent in sysfs.
    let sys = std::fs::canonicalize(format!("/sys/class/block/{device}")).into_diagnostic()?;
    let disk = if sys.join("partition").exists() {
        sys.parent().map(Path::to_path_buf).unwrap_or(sys)
    } else {
        sys
    };
    let delete = disk.join("device/delete");
    if delete.exists() {
        std::fs::write(&delete, "1").into_diagnostic()?;
    }
    Ok(())
}
