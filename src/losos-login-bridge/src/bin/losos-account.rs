//! `losos-account`: adds and changes people's accounts, as root, for
//! `losos-admin-call call losos-account` (nixos/modules/accounts.nix).
//!
//!     losos-account create <user> administrator|standard
//!                                     # their full name and password on stdin, a line each
//!     losos-account rename <user>     # their full name on stdin
//!     losos-account administrator|standard <user>
//!
//! What it says is one line, for Settings to show.

use std::{
    io::{self, Read},
    process::ExitCode,
};

use losos_login_bridge::{account::Order, Error};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut input = String::new();
    let done = io::stdin()
        .read_to_string(&mut input)
        .map_err(Error::from)
        .and_then(|_| Order::parse(&args, &input))
        .and_then(|order| order.run());
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
