//! Entry point for the compositor and for the `shell` helper role.

use lexopt::prelude::*;
use miette::{Context, IntoDiagnostic};
use smithay_tauri::compositor::{Backend, Config, ShellLaunch};
use std::ffi::OsString;
use std::path::PathBuf;
use tracing_subscriber::EnvFilter;

fn main() -> miette::Result<()> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let is_shell = args.first().and_then(|arg| arg.to_str()) == Some("shell");

    init_tracing()?;

    if is_shell {
        return smithay_tauri::shell::run();
    }

    match parse_args(args)? {
        Some(config) => smithay_tauri::compositor::run(config),
        None => Ok(()),
    }
}

fn init_tracing() -> miette::Result<()> {
    let filter = match std::env::var("RUST_LOG") {
        Ok(value) if !value.trim().is_empty() => {
            EnvFilter::try_new(value).unwrap_or_else(|_| EnvFilter::new("info"))
        }
        _ => EnvFilter::new("info"),
    };

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .without_time()
        .try_init()
        .map_err(|error| miette::miette!("initialising tracing: {error}"))
}

fn parse_args(args: Vec<OsString>) -> miette::Result<Option<Config>> {
    let mut parser = lexopt::Parser::from_args(args);

    let mut backend = None;
    let mut size = (1280, 800);
    let mut reserve_left = 280;
    let mut gap = 8;
    let mut no_shell = false;
    let mut shell_program = None;
    let mut ipc_path = None;
    let mut spawn = Vec::new();

    while let Some(arg) = parser.next().into_diagnostic()? {
        match arg {
            Short('h') | Long("help") => {
                print_help();
                return Ok(None);
            }
            Long("backend") => {
                let value = parser.value().into_diagnostic()?.string().into_diagnostic()?;
                backend = Some(match value.as_str() {
                    "headless" => Backend::Headless,
                    "winit" => Backend::Winit,
                    other => {
                        return Err(miette::miette!(
                            "invalid backend '{other}': expected headless or winit"
                        ));
                    }
                });
            }
            Long("size") => {
                let value = parser.value().into_diagnostic()?.string().into_diagnostic()?;
                size = parse_size(&value)?;
            }
            Long("reserve-left") => {
                reserve_left = parser.value().into_diagnostic()?.parse().into_diagnostic()?;
            }
            Long("gap") => {
                gap = parser.value().into_diagnostic()?.parse().into_diagnostic()?;
            }
            Long("no-shell") => no_shell = true,
            Long("shell-program") => {
                let value = parser.value().into_diagnostic()?.string().into_diagnostic()?;
                shell_program = Some(PathBuf::from(value));
            }
            Long("ipc") => {
                let value = parser.value().into_diagnostic()?.string().into_diagnostic()?;
                ipc_path = Some(PathBuf::from(value));
            }
            Long("spawn") => {
                let value = parser.value().into_diagnostic()?.string().into_diagnostic()?;
                let argv: Vec<String> = value.split_ascii_whitespace().map(str::to_owned).collect();
                if argv.is_empty() {
                    return Err(miette::miette!("--spawn needs a non-empty command"));
                }
                spawn.push(argv);
            }
            other => return Err(miette::miette!("{}", other.unexpected())),
        }
    }

    let backend = backend.unwrap_or_else(default_backend);
    let shell = if no_shell {
        None
    } else {
        let program = match shell_program {
            Some(program) => program,
            None => std::env::current_exe()
                .into_diagnostic()
                .wrap_err("finding the current executable for the shell")?,
        };
        Some(ShellLaunch {
            program,
            args: vec!["shell".to_string()],
        })
    };

    Ok(Some(Config {
        backend,
        size,
        reserve_left,
        gap,
        shell,
        spawn,
        ipc_path,
    }))
}

fn default_backend() -> Backend {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some() {
        Backend::Winit
    } else {
        Backend::Headless
    }
}

fn parse_size(value: &str) -> miette::Result<(i32, i32)> {
    let Some((width, height)) = value.split_once('x').or_else(|| value.split_once('X')) else {
        return Err(miette::miette!("invalid size '{value}': expected WxH"));
    };

    let width = width
        .parse::<i32>()
        .into_diagnostic()
        .wrap_err_with(|| format!("invalid width in size '{value}'"))?;
    let height = height
        .parse::<i32>()
        .into_diagnostic()
        .wrap_err_with(|| format!("invalid height in size '{value}'"))?;

    Ok((width, height))
}

fn print_help() {
    println!(
        "\
smithay-tauri [OPTIONS]

Run the Smithay compositor. `smithay-tauri shell` runs the Tauri shell instead.

Options:
  --backend <headless|winit>  Backend to use (default: winit when WAYLAND_DISPLAY
                              or DISPLAY is set, otherwise headless)
  --size <WxH>                Output size (default: 1280x800)
  --reserve-left <N>          Left strip reserved for the shell (default: 280)
  --gap <N>                   Gap between tiled windows (default: 8)
  --no-shell                  Do not launch the shell
  --shell-program <PATH>      Shell executable (default: this executable)
  --ipc <PATH>                IPC socket path
  --spawn <CMD>               Spawn a command at startup (repeatable)
  -h, --help                  Print this help"
    );
}
