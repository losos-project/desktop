//! `create`: the machine's disk and CDs in libvirt's pool, and its first
//! definition.

use std::path::Path;

use losos_gaming::domain::{self, Os, Screen};
use losos_gaming::linux;
use miette::{bail, miette, IntoDiagnostic, WrapErr};

use super::machine::{define, spec, virsh};

/// `create`: defines the machine with Windows' CDs in it, or Ubuntu's.
pub(super) fn create(sys: &Path, args: &[String]) -> miette::Result<()> {
    let mut cds = Vec::new();
    let mut disk_gib = 256u64;
    let mut screen = Screen::LookingGlass;
    let mut screen_given = false;
    let mut os = Os::Windows;
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().ok_or_else(|| miette!("{arg} needs a value"));
        match arg.as_str() {
            "--linux" => os = Os::Linux,
            "--cd" => cds.push(value()?.clone()),
            "--disk-gib" => disk_gib = value()?.parse().into_diagnostic()?,
            "--screen" => {
                let v = value()?;
                screen = Screen::parse(v).ok_or_else(|| miette!("no screen called {v}"))?;
                screen_given = true;
            }
            other => return Err(miette!("unknown argument {other}")),
        }
    }
    if os == Os::Linux {
        if !cds.is_empty() {
            bail!("--linux downloads Ubuntu itself; it takes no --cd");
        }
        // The session runs on the card's own screen, since Looking
        // Glass's host is a Windows program here.
        if screen_given && screen != Screen::Monitor {
            bail!("the Linux machine draws on a screen plugged into the card: --screen monitor");
        }
        screen = Screen::Monitor;
    } else if cds.is_empty() {
        bail!("usage: losos-gaming create --cd <windows.iso> [--cd <more.iso>] [--disk-gib <n>] [--screen looking-glass|monitor]\n       losos-gaming create --linux [--disk-gib <n>]");
    }
    if virsh(&["dominfo", domain::NAME]).is_ok() {
        bail!("there is a gaming machine already; `virsh undefine --nvram gaming` removes it");
    }
    if os == Os::Linux {
        return create_linux(sys, disk_gib);
    }
    // Uploaded into libvirt's pool, as losos-machine does with a machine's CDs:
    // QEMU runs as its own user, which cannot read a person's home.
    let mut media = Vec::new();
    for (i, cd) in cds.iter().enumerate() {
        let volume = format!("losos-gaming-cd{i}.iso");
        let size = std::fs::metadata(cd)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot read {cd}"))?
            .len();
        let _ = virsh(&["vol-delete", "--pool", "default", &volume]);
        virsh(&[
            "vol-create-as",
            "default",
            &volume,
            &size.to_string(),
            "--format",
            "raw",
        ])?;
        tracing::info!(cd, volume, "copying the CD into libvirt's pool");
        virsh(&["vol-upload", "--pool", "default", &volume, cd])?;
        media.push(volume);
    }
    if virsh(&["vol-info", "--pool", "default", domain::DISK]).is_err() {
        virsh(&[
            "vol-create-as",
            "default",
            domain::DISK,
            &format!("{disk_gib}G"),
            "--format",
            "qcow2",
        ])?;
    }
    define(&spec(sys, Os::Windows, screen, true, media)?)?;
    println!("Defined the gaming machine. `losos-gaming start` starts Windows' installer.");
    Ok(())
}

/// `create --linux`: Ubuntu's cloud image as the machine's disk, grown to
/// `disk_gib`, and the CD cloud-init provisions it from at its first
/// start (linux.rs). The image comes down into a scratch directory, which
/// goes when this is done.
fn create_linux(sys: &Path, disk_gib: u64) -> miette::Result<()> {
    // Fail before the download if the machine could not be defined.
    spec(
        sys,
        Os::Linux,
        Screen::Monitor,
        true,
        vec![linux::SEED_VOLUME.to_owned()],
    )?;
    // A folder of this run's own, new and private: the image and the seed
    // that go into the VM's disk are not left where another person's name
    // for a folder could be waiting.
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let scratch =
        std::env::temp_dir().join(format!("losos-gaming-{}-{unique:x}", std::process::id()));
    {
        use std::os::unix::fs::DirBuilderExt as _;
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&scratch)
            .into_diagnostic()?;
    }
    let result = create_linux_in(sys, disk_gib, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

fn create_linux_in(sys: &Path, disk_gib: u64, scratch: &Path) -> miette::Result<()> {
    let image = linux::fetch_image(scratch)?;
    let seed = linux::seed_iso(scratch)?;
    // Uploaded into libvirt's pool, as losos-machine does with a machine's disk and
    // CDs: QEMU runs as its own user, which cannot read the scratch
    // directory or a person's home.
    let upload = |volume: &str, path: &Path, format: &str| -> miette::Result<()> {
        let size = std::fs::metadata(path).into_diagnostic()?.len();
        let _ = virsh(&["vol-delete", "--pool", "default", volume]);
        virsh(&[
            "vol-create-as",
            "default",
            volume,
            &size.to_string(),
            "--format",
            format,
        ])?;
        tracing::info!(volume, "copying into libvirt's pool");
        virsh(&[
            "vol-upload",
            "--pool",
            "default",
            volume,
            &path.to_string_lossy(),
        ])
        .map(drop)
    };
    upload(linux::DISK, &image, "qcow2")?;
    virsh(&[
        "vol-resize",
        "--pool",
        "default",
        linux::DISK,
        &format!("{disk_gib}G"),
    ])?;
    upload(linux::SEED_VOLUME, &seed, "raw")?;
    define(&spec(
        sys,
        Os::Linux,
        Screen::Monitor,
        true,
        vec![linux::SEED_VOLUME.to_owned()],
    )?)?;
    println!(
        "Defined the gaming machine. `losos-gaming start` starts Ubuntu, which sets itself up and powers off; then `losos-gaming ready` and `losos-gaming start`."
    );
    Ok(())
}
