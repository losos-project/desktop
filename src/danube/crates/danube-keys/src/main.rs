//! `danube-keys`: asks the security keys on USB for Danube. Danube is a
//! Flatpak, and no device of this computer's is in its sandbox, so systemd
//! listens on a socket that only Danube's sandbox has
//! (nixos/modules/danube-flatpak.nix) and starts this at the first request.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use listenfd::ListenFd;

fn main() -> ExitCode {
    let Ok(Some(socket)) = ListenFd::from_env().take_unix_listener(0) else {
        eprintln!("danube-keys: systemd starts this with its socket, danube-keys.socket");
        return ExitCode::FAILURE;
    };
    danube_webauthn::serve(&socket);
    ExitCode::SUCCESS
}
