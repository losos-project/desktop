use std::ptr;

use super::*;

#[test]
fn each_decision_has_its_code() {
    assert_eq!(Answer::of(|| Decision::StepAside), sys::PAM_IGNORE);
    assert_eq!(Answer::of(|| Decision::Ready), sys::PAM_SUCCESS);
    assert_eq!(Answer::of(|| Decision::Refused), sys::PAM_AUTH_ERR);
    assert_eq!(
        Answer::of(|| Decision::Unavailable),
        sys::PAM_AUTHINFO_UNAVAIL
    );
    assert_eq!(Answer::of(|| Decision::Failed), sys::PAM_SYSTEM_ERR);
}

#[test]
fn a_panic_is_a_system_error() {
    assert_eq!(Answer::of(|| panic!("a bug")), sys::PAM_SYSTEM_ERR);
}

#[test]
fn copies_the_arguments_it_is_given() {
    let given = [c"bin=/usr/bin".as_ptr(), c"debug".as_ptr()];
    // SAFETY: two strings, counted.
    let args = unsafe { Module::arguments(2, given.as_ptr()) };
    assert_eq!(args, ["bin=/usr/bin", "debug"]);
    for none in [0, -1] {
        // SAFETY: no string is read.
        assert_eq!(unsafe { Module::arguments(none, ptr::null()) }.len(), 0);
    }
}

#[test]
fn no_handle_is_a_system_error() {
    // SAFETY: no arguments, and a null handle is what this checks.
    let code = unsafe { Module::pam_sm_authenticate(ptr::null_mut(), 0, 0, ptr::null()) };
    assert_eq!(code, sys::PAM_SYSTEM_ERR);
}
