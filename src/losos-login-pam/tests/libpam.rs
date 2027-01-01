//! The built module, loaded by the real libpam from a stack that names it.

mod session;

// The module `sys`, which build.rs writes from libpam's headers.
include!(concat!(env!("OUT_DIR"), "/pam.rs"));

use std::{env, fs, path::PathBuf};

use session::Session;

/// The module Cargo built for this test. Each thing Cargo builds of a package
/// has a folder of its own, `<package>/<hash>/out`, and the newest is the one.
fn module() -> PathBuf {
    let test = env::current_exe().unwrap();
    let package = test.ancestors().nth(3).unwrap();
    let built = fs::read_dir(package).unwrap().filter_map(|folder| {
        let module = folder.ok()?.path().join("out/liblosos_login_pam.so");
        Some((module.metadata().ok()?.modified().ok()?, module))
    });
    let newest = built.max();
    newest.expect("Cargo built no liblosos_login_pam.so").1
}

#[test]
fn libpam_loads_the_module_and_finds_both_functions() {
    let module = module();
    // This computer has not joined a box, so both functions answer
    // PAM_IGNORE, and pam_permit decides. A module that does not load, or
    // lacks a function, would be PAM_MODULE_UNKNOWN, which `die` returns.
    let stack = format!(
        "auth [ignore=ignore default=die] {} bin=/nowhere\nauth required pam_permit.so\n",
        module.display()
    );
    let session = Session::start(&stack, Some(c"ada"), vec![]);
    // SAFETY: the session keeps the handle alive.
    let (login, credentials) = unsafe {
        (
            sys::pam_authenticate(session.pamh, 0),
            sys::pam_setcred(session.pamh, 0),
        )
    };
    assert_eq!((login, credentials), (sys::PAM_SUCCESS, sys::PAM_SUCCESS));
    assert_eq!(session.screen().shown, []);
}
