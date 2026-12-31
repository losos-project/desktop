//! The host's half of app windows (docs/app-windows.md): a guest's apps in
//! this desktop's app grid and palette, and each of its windows as a window
//! here, from a guest that runs an app server such as `macos-app-server`.
//!
//!     app-windows [OPTIONS] show             show the guest's windows, and keep its apps listed
//!     app-windows [OPTIONS] apps             list the guest's apps here, and print them
//!     app-windows [OPTIONS] open ID [FILE]   start an app, with a file of the guest's if one
//!                                            is named, and show its windows if nothing does
//!     app-windows [OPTIONS] open-file FILE   open a file of the guest's as its own file
//!                                            manager would, and show the windows
//!     app-windows [OPTIONS] files            the guest's files, as SFTP on this program's
//!                                            standard input and output (docs/router.md)
//!     app-windows [OPTIONS] record SCRIPT OUT
//!                                            run a test script with no screen (record.rs)
//!     app-windows [OPTIONS] replay FILE [SPEED]
//!                                            show a recording's windows, timed as they came
//!     app-windows [OPTIONS] send FILE...     hand files to the guest and open them there
//!     app-windows [OPTIONS] watch DIR [EXTENSION...]
//!                                            hand over each such file that lands in DIR
//!                                            (dmg, pkg and mpkg when none are named)
//!
//!     --server HOST:PORT   the guest's app server (127.0.0.1:7180)
//!     --token-file PATH    its secret ($XDG_CONFIG_HOME/app-windows/PREFIX/token)
//!     --prefix NAME        what app ids here start with (macos)
//!     --name NAME          what the guest is called in app descriptions (macOS)
//!     --exec COMMAND       what an app's entry runs, before `open ID`
//!                          (this program with these options)
//!     --wait SECONDS       how long `show` waits for the guest to answer (120)
//!     --software           decode on the processor even where the GPU could

mod apps;
mod decode;
#[cfg(unix)]
mod derisk;
mod files;
mod frames;
mod link;
mod options;
mod own_files;
mod record;
#[cfg(target_os = "linux")]
mod show;
mod stream;
#[cfg(target_os = "linux")]
mod used;
#[cfg(target_os = "linux")]
mod wayland;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use app_windows_entries as entries;

use apps::{apps, open};
#[cfg(not(target_os = "linux"))]
use options::Options;
use options::{parse, usage};
#[cfg(target_os = "linux")]
use show::{replay, show};

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse(&mut args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("app-windows: {e}");
            return usage();
        }
    };
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["show"] => show(&options),
        ["apps"] => apps(&options),
        ["open", id] => open(&options, id, None),
        ["open", id, file] => open(&options, id, Some(file)),
        ["open-file", file] => open(&options, "", Some(file)),
        // sshfs adds what it would tell ssh.
        ["files", ..] => own_files::OwnFiles::pass(&options),
        ["record", script, out] => match record::main(
            &options.target,
            Path::new(script),
            Path::new(out),
            options.hardware,
        ) {
            Ok(true) => Ok(()),
            Ok(false) => Err("the script failed; see the report".into()),
            Err(e) => Err(e),
        },
        ["send", paths @ ..] if !paths.is_empty() => {
            let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
            // What "Open in macOS" runs, so it waits for a guest that is
            // still starting.
            options
                .waiting(link::connect)
                .and_then(|(_, link, mut reader)| files::send(&link, &mut reader, &paths, true))
                .map(|saved| {
                    for there in saved {
                        println!("{there}");
                    }
                })
        }
        ["watch", folder, extensions @ ..] => {
            let extensions: Vec<String> = if extensions.is_empty() {
                files::MAC_PACKAGES
                    .iter()
                    .map(ToString::to_string)
                    .collect()
            } else {
                extensions
                    .iter()
                    .map(|x| x.trim_start_matches('.').to_owned())
                    .collect()
            };
            files::watch(&options.target, Path::new(folder), &extensions)
        }
        ["replay", file] => replay(&options, Path::new(file), 1.0),
        ["replay", file, speed] => match speed.parse() {
            Ok(speed) if speed > 0.0 => replay(&options, Path::new(file), speed),
            _ => Err(format!("{speed} is not a speed")),
        },
        _ => return usage(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("app-windows: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn show(_: &Options) -> Result<(), String> {
    Err("showing windows needs a Wayland desktop; `record` works anywhere".into())
}

#[cfg(not(target_os = "linux"))]
fn replay(options: &Options, _: &Path, _: f64) -> Result<(), String> {
    show(options)
}
