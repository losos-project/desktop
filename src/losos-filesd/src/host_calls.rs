//! What the host calls for: the list of volumes, one over SFTP, and one
//! ejected.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use losos_filesd::{device_of, names, valid_name, EJECTED, MEDIA, VOLUMES};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};

use crate::{read_config, run, CONFIG};

fn volumes() -> String {
    std::fs::read_to_string(VOLUMES).unwrap_or_default()
}

pub fn list() -> Result<()> {
    print!("{}", volumes());
    Ok(())
}

/// Serves one volume with OpenSSH's sftp-server on stdin and stdout, which
/// losos-vm-call carries to the host's sshfs. It starts in the volume; the
/// rest of this machine is nothing but BusyBox and holds nothing of anyone's.
pub fn sftp(name: &str) -> Result<()> {
    if !valid_name(name) || !names(&volumes()).iter().any(|n| n == name) {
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

/// Unmounts a volume, writing out what it holds, and tells the kernel its
/// device is gone, so it can be pulled out; it stays unmounted until it is
/// plugged in again.
pub fn eject(name: &str) -> Result<()> {
    let text = volumes();
    let device = device_of(&text, name).ok_or_else(|| miette!("no volume {name}"))?;
    std::fs::write(Path::new(EJECTED).join(&device), "").into_diagnostic()?;
    let path = Path::new(MEDIA).join(name);
    // The host's connections to it end first: each sftp-server started in
    // the volume, whose host side then lets go of its mount.
    for _ in 0..20 {
        let serving: Vec<i32> = std::fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
            .filter(|pid| {
                std::fs::read_link(format!("/proc/{pid}/cwd")).is_ok_and(|cwd| cwd == path)
            })
            .collect();
        if serving.is_empty() {
            break;
        }
        for pid in serving {
            // SAFETY: a plain syscall on integers.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if !run("umount", &[&path.to_string_lossy()]) {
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
