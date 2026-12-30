//! `losos-folders MOUNTPOINT [BACKEND]`: a person's folders as their Flatpak
//! apps see them (docs/flatpak-folders.md), mounted at MOUNTPOINT until this
//! program ends. BACKEND is the portal backend that asks the person.

use std::io::IsTerminal;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use fuser::{Config, MountOption, Session};
use losos_folders::answers::Answers;
use losos_folders::desk::SessionDesk;
use losos_folders::store::Store;
use losos_folders::view::View;
use losos_folders::{Folders, Installations};
use miette::{miette, IntoDiagnostic, Result, WrapErr};
use tracing::warn;
use tracing_subscriber::EnvFilter;
use zbus::blocking::Connection;

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn,fuser=error,losos_folders=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .without_time()
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        [at] => serve(Path::new(at), "org.freedesktop.impl.portal.desktop.losos"),
        [at, backend] => serve(Path::new(at), backend),
        _ => Err(miette!("usage: losos-folders MOUNTPOINT [BACKEND]")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:?}");
            ExitCode::FAILURE
        }
    }
}

fn serve(at: &Path, backend: &str) -> Result<()> {
    let folder =
        |name: &str, otherwise: PathBuf| std::env::var_os(name).map_or(otherwise, PathBuf::from);
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| miette!("no HOME"))?;
    let config = folder("XDG_CONFIG_HOME", home.join(".config"));
    let data = folder("XDG_DATA_HOME", home.join(".local/share"));
    let installed = Arc::new(Installations {
        person: folder("FLATPAK_USER_DIR", data.join("flatpak")),
        computer: folder("FLATPAK_SYSTEM_DIR", "/var/lib/flatpak".into()),
    });

    let bus = Connection::session()
        .into_diagnostic()
        .wrap_err("the session bus")?;
    let store = Store(bus.clone());
    let desk = SessionDesk::new(bus, backend.to_owned(), Arc::clone(&installed));
    let answers = Answers::new(desk);
    let heard = Arc::clone(&answers);
    thread::spawn(move || {
        if let Err(e) = store.follow(&heard) {
            warn!(error = %e, "changes in the permission store are not heard");
        }
    });

    // The kernel takes the app's own mask off a new file's permissions.
    rustix::process::umask(rustix::fs::Mode::empty());
    let mut options = Config::default();
    options.mount_options = vec![
        MountOption::FSName("losos-folders".to_owned()),
        MountOption::Subtype("losos-folders".to_owned()),
        MountOption::AutoUnmount,
    ];
    options.n_threads = Some(4);
    let view = View::new(home, config, installed, answers);
    let mounted = Session::new(Folders::new(view), at, &options)
        .into_diagnostic()
        .wrap_err_with(|| format!("mounting {}", at.display()))?;
    // systemd starts what comes after this only now (Type=notify).
    if let Some(socket) = std::env::var_os("NOTIFY_SOCKET") {
        let told = UnixDatagram::unbound().and_then(|to| to.send_to(b"READY=1", socket));
        told.into_diagnostic().wrap_err("telling systemd")?;
    }
    mounted.run().into_diagnostic()
}
