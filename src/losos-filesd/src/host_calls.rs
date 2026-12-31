//! What the host calls for: the list of volumes, one over SFTP, and one
//! ejected.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use losos_filesd::{valid_name, VolumeList, EJECTED, MEDIA, VOLUMES};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use rustix::process::{kill_process, Pid, Signal};

use crate::unlocked::Unlocked;
use crate::{read_config, run, CONFIG};

fn volumes() -> VolumeList {
    VolumeList::read(std::fs::read_to_string(VOLUMES).unwrap_or_default())
}

pub fn list() {
    print!("{}", volumes().text());
}

/// Serves one volume with OpenSSH's sftp-server on stdin and stdout, which
/// losos-vm-call carries to the host's sshfs. It starts in the volume; the
/// rest of this machine is nothing but BusyBox and holds nothing of anyone's.
pub fn sftp(name: &str) -> Result<()> {
    if !valid_name(name) || !volumes().names().any(|n| n == name) {
        bail!("no volume {name}");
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

/// The sftp-servers that serve the volume at `path`: each one started in it.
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

/// Unmounts a volume, writing out what it holds, and tells the kernel its
/// device is gone, so it can be pulled out; it stays unmounted until it is
/// plugged in again.
pub fn eject(name: &str) -> Result<()> {
    let volumes = volumes();
    let device = volumes
        .device_of(name)
        .ok_or_else(|| miette!("no volume {name}"))?;
    let path = Path::new(MEDIA).join(name);
    // The host's connections to it end first, and its side then lets go of
    // its mount. One it opens meanwhile, from the list it had, ends as well.
    let unmounted = (0..20).any(|_| {
        let servers = serving(&path);
        if servers.is_empty() && run("umount", &[&path.to_string_lossy()]) {
            return true;
        }
        for pid in servers {
            let _ = kill_process(pid, Signal::TERM);
        }
        std::thread::sleep(Duration::from_millis(100));
        false
    });
    if !unmounted {
        bail!("{name} is in use");
    }
    // Only now: the daemon unmounts whatever is marked, without waiting for
    // what is still to be written.
    std::fs::write(Path::new(EJECTED).join(device), "").into_diagnostic()?;
    let _ = std::fs::remove_dir(&path);
    // A share is let go of until the machine next starts.
    if device.starts_with("share:") {
        return Ok(());
    }
    // What the drive has is the encrypted volume that this is the inside of.
    let unlocked = Unlocked::of(device);
    let device = unlocked.as_ref().map_or(device, Unlocked::encrypted);
    if let Some(unlocked) = &unlocked {
        std::fs::write(Path::new(EJECTED).join(device), "").into_diagnostic()?;
        unlocked.lock();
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
