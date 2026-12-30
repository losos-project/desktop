//! `pam_losos_login.so`: the two functions libpam calls, and the calls back
//! into libpam. losos-login-bridge's `pam` module decides about the login.
//!
//! Nothing here is public Rust. libpam finds the functions by their names.

mod answer;
mod entry;
mod handle;
#[cfg(test)]
#[path = "../tests/session/mod.rs"]
mod session;

// The module `sys`, which build.rs writes from libpam's headers.
include!(concat!(env!("OUT_DIR"), "/pam.rs"));
