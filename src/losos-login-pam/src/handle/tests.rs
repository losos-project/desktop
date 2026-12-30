use std::ffi::CStr;

use super::*;
use crate::session::Session;

/// A handle of the real libpam, whose stack no test here runs.
fn session(user: Option<&CStr>, typed: Vec<&'static CStr>) -> Session {
    Session::start("auth required pam_permit.so\n", user, typed)
}

fn handle(session: &Session) -> Handle<'_> {
    // SAFETY: the session keeps the handle alive, and the test uses only this.
    unsafe { Handle::new(session.pamh) }.unwrap()
}

#[test]
fn asks_and_tells_in_the_style_each_line_has() {
    let session = session(None, vec![c"123456", c"old-secret"]);
    let mut handle = handle(&session);
    assert_eq!(handle.ask("Code: ", true).as_deref(), Some("123456"));
    assert_eq!(
        handle.ask("Previous password: ", false).as_deref(),
        Some("old-secret")
    );
    handle.tell("100%s of a %n", true);
    handle.tell("Setting up\0…", false);
    assert_eq!(handle.ask("Nobody types: ", true), None);
    assert_eq!(
        session.screen().shown,
        [
            (sys::PAM_PROMPT_ECHO_ON, "Code: ".into()),
            (sys::PAM_PROMPT_ECHO_OFF, "Previous password: ".into()),
            (sys::PAM_ERROR_MSG, "100%s of a %n".into()),
            (sys::PAM_TEXT_INFO, "Setting up…".into()),
            (sys::PAM_PROMPT_ECHO_ON, "Nobody types: ".into()),
        ]
    );
}

#[test]
fn takes_the_user_libpam_knows_or_asks_for() {
    let named = session(Some(c"ada"), vec![]);
    assert_eq!(handle(&named).user().as_deref(), Some("ada"));
    assert_eq!(named.screen().shown, []);
    let asked = session(None, vec![c"bob"]);
    assert_eq!(handle(&asked).user().as_deref(), Some("bob"));
    let silent = session(None, vec![]);
    assert_eq!(handle(&silent).user(), None);
}

#[test]
fn refuses_no_handle_and_the_password_outside_a_module() {
    // SAFETY: null is allowed.
    assert!(unsafe { Handle::new(ptr::null_mut()) }.is_none());
    // libpam keeps PAM_AUTHTOK from applications, which a test is.
    let session = session(Some(c"ada"), vec![c"secret"]);
    assert_eq!(handle(&session).password(), None);
}
