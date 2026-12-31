//! The server on its standard input and output, for a system that starts it
//! for each connection, as adb does in Android.

use std::{io, process::ExitCode};

use app_windows_files::Server;

fn main() -> ExitCode {
    match Server::serve(io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("serve-files: {why}");
            ExitCode::FAILURE
        }
    }
}
