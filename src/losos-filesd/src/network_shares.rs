//! Network shares: kept, forgotten and mounted.

use std::io;
use std::path::{Path, PathBuf};

use losos_filesd::fstab::{Entry, Private};
use losos_filesd::{parse_url, valid_name, Share, MEDIA};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use tracing::warn;

use crate::{read_config, run, CONFIG};

/// The share being mounted, for as long as that takes.
const SHARE_TABLE: &str = "/etc/losos-share.fstab";

pub fn load_shares(dir: &Path) -> Vec<Share> {
    let mut all: Vec<Share> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "conf"))
        .filter_map(|e| Share::from_text(&std::fs::read_to_string(e.path()).ok()?))
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

pub fn mount_share(share: &Share) -> bool {
    let path = Path::new(MEDIA).join(&share.name);
    let _ = std::fs::create_dir_all(&path);
    let target = path.to_string_lossy();
    let ok = if share.fstype == "davfs" {
        // davfs2 reads its credentials from its secrets file, never the
        // command line.
        let secrets = format!(
            "\"{}\" \"{}\" \"{}\"\n",
            share.source,
            share.user.replace('"', "\\\""),
            share.password.replace('"', "\\\"")
        );
        let _ = std::fs::create_dir_all("/etc/davfs2");
        let written = Private(Path::new("/etc/davfs2/secrets"))
            .write(&secrets)
            .is_ok()
            && std::fs::write(
                "/etc/davfs2/davfs2.conf",
                "dav_user root\ndav_group root\nuse_locks 0\n",
            )
            .is_ok();
        written
            && run(
                "mount.davfs",
                &[&share.source, &target, "-o", "nosuid,nodev,noexec"],
            )
    } else {
        let table = Private(Path::new(SHARE_TABLE));
        let entry = Entry {
            share,
            target: &target,
        };
        // Without a mount helper, which would be told the options again.
        let ok =
            table.write(&entry.line()).is_ok() && run("mount", &["-i", "-T", SHARE_TABLE, &target]);
        let _ = std::fs::remove_file(SHARE_TABLE);
        ok
    };
    if !ok {
        warn!(
            name = share.name,
            source = share.source,
            "cannot mount the share"
        );
        let _ = std::fs::remove_dir(&path);
    }
    ok
}

fn shares_dir() -> Result<PathBuf> {
    read_config(CONFIG)?
        .shares
        .ok_or_else(|| miette!("this machine keeps no network shares"))
}

/// Keeps a share; the daemon mounts it at its next look.
pub fn add_share(name: &str, url: &str) -> Result<()> {
    if !valid_name(name) {
        bail!("{name:?} cannot be a share's name");
    }
    let (fstype, source) = parse_url(url)
        .ok_or_else(|| miette!("{url} is not an smb://, nfs:// or davs:// address"))?;
    let mut input = String::new();
    io::Read::read_to_string(&mut io::stdin(), &mut input).into_diagnostic()?;
    let mut lines = input.lines();
    let share = Share {
        name: name.to_owned(),
        fstype: fstype.to_owned(),
        source,
        user: lines.next().unwrap_or("").trim().to_owned(),
        password: lines.next().unwrap_or("").to_owned(),
    };
    if share.user.contains([',', '\n']) {
        bail!("a user name cannot hold a comma");
    }
    let dir = shares_dir()?;
    std::fs::create_dir_all(&dir).into_diagnostic()?;
    let path = dir.join(format!("{name}.conf"));
    let partial = path.with_extension("partial");
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&partial)
            .into_diagnostic()?;
        file.write_all(share.to_text().as_bytes())
            .into_diagnostic()?;
        file.sync_all().into_diagnostic()?;
    }
    std::fs::rename(&partial, &path).into_diagnostic()?;
    Ok(())
}

/// Forgets a share; the daemon unmounts it at its next look.
pub fn remove_share(name: &str) -> Result<()> {
    if !valid_name(name) {
        bail!("no share {name}");
    }
    let path = shares_dir()?.join(format!("{name}.conf"));
    std::fs::remove_file(&path)
        .into_diagnostic()
        .wrap_err_with(|| format!("no share {name}"))
}
