//! Reporting a problem as a GitHub issue: what the installer does after a
//! failed install, and what `losos-report` does for the desktop when a window
//! stops responding, a service fails or an action never finishes.
//!
//! What a report says, its fingerprint, what redaction takes out and
//! GitHub's device flow are `losos-report-core`'s, from
//! losos-project/common, which LosOS files its box's problems with too. This
//! crate is the desktop's side: it reads the machine, and reaches GitHub with
//! curl ([`Curl`]). The person signs in with the device flow: derisk shows
//! the code with a QR code for github.com/login/device, and the person
//! approves it on a phone or another computer. The token that comes back
//! lives in this process's memory for the one report and is never written
//! down. It belongs to a GitHub App whose only permission is issues.
//!
//! Nothing goes in a report that the person cannot read before sending it:
//! derisk shows the whole text, and redaction has already taken out what
//! says where the machine is.
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

mod curl;
pub mod problem;
pub mod serve;

pub use curl::Curl;
pub use losos_report_core::{
    Failure, Limit, LogLines, OsRelease, Progress, Refusal, Report, ReportText, Source, System,
    SystemFiles, Target,
};

/// This machine's System table rows, read from sysfs and procfs, with
/// `release` as the image's version.
#[must_use]
pub fn this_system(release: String) -> System {
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
    let files = SystemFiles {
        cpuinfo: read("/proc/cpuinfo"),
        meminfo: read("/proc/meminfo"),
        vendor: read("/sys/class/dmi/id/sys_vendor"),
        product: read("/sys/class/dmi/id/product_name"),
        kernel: read("/proc/sys/kernel/osrelease"),
        efi: Path::new("/sys/firmware/efi").exists(),
        ..SystemFiles::default()
    };
    System {
        release,
        ..System::from_files(&files, std::env::consts::ARCH)
    }
}

/// This image's version and architecture, for [`System::release`]:
/// os-release's `IMAGE_VERSION` when it has one.
#[must_use]
pub fn this_release() -> String {
    let os_release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let arch = std::env::consts::ARCH;
    match OsRelease(&os_release).version() {
        Some(version) => format!("{version}, {arch}"),
        None => arch.to_owned(),
    }
}

/// The lines `journalctl` prints for `args`, oldest first, uncoloured and
/// unpaged; none when it cannot run.
#[must_use]
pub fn journal(args: &[&str]) -> Vec<String> {
    Command::new("journalctl")
        // --quiet leaves out "-- No entries --", which would read as a
        // line of the log.
        .args(["--no-pager", "--quiet", "--output=short-monotonic"])
        .args(args)
        .env("SYSTEMD_COLORS", "0")
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The folder the request bodies go through, for this person alone. It is
/// made here and must not be there already, unless this program made it: a
/// folder someone else made first is theirs to look into.
fn make_private(scratch: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    match fs::DirBuilder::new().mode(0o700).create(scratch) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            // A real folder (not a link), and only its owner can take
            // the others' access from it.
            if fs::symlink_metadata(scratch)?.is_dir() {
                fs::set_permissions(scratch, fs::Permissions::from_mode(0o700))
            } else {
                Err(e)
            }
        }
        other => other,
    }
}

/// Signs in with the device flow, then files `report` under `target` with
/// `body` (its own, or [`Report::with_note`]'s), telling `progress` as it
/// goes. Request bodies go through `scratch`.
///
/// # Errors
/// If `scratch` cannot be made private, GitHub refuses, or `cancel` is set.
pub fn send(
    target: &Target,
    report: &Report,
    body: &str,
    scratch: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Progress),
) -> Result<(), String> {
    make_private(scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let mut curl = Curl { scratch, cancel };
    target
        .send(report, body, &mut curl, &mut progress)
        .map_err(|refusal| refusal.to_string())
}
