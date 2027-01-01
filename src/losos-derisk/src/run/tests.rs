use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;
use std::time::Duration;

use super::Next;

/// What follows a program that lasted `seconds` and ended as in `wait(2)`.
fn after(status: i32, seconds: u64, unseen: bool) -> Next {
    Next::after(
        ExitStatus::from_raw(status),
        Duration::from_secs(seconds),
        unseen,
    )
}

const fn code(code: i32) -> i32 {
    code << 8
}

#[test]
fn a_program_that_fails_at_once_is_replaced() {
    assert_eq!(after(code(1), 2, false), Next::Replace);
    assert_eq!(after(code(127), 2, false), Next::Replace);
    assert_eq!(after(11, 2, false), Next::Replace);
}

#[test]
fn a_login_that_ends_well_is_over() {
    assert_eq!(after(code(0), 2, false), Next::End);
    assert_eq!(after(code(0), 3600, false), Next::End);
    // The screen was taken from it, as at a shutdown.
    assert_eq!(after(code(1), 3600, false), Next::End);
    assert_eq!(after(15, 2, false), Next::End);
}

#[test]
fn a_later_crash_is_noted_for_the_next_login() {
    assert_eq!(after(11, 3600, false), Next::EndAndNote);
    assert_eq!(after(code(101), 3600, false), Next::EndAndNote);
    assert_eq!(after(9, 3600, false), Next::End);
}

#[test]
fn a_login_screen_that_never_showed_is_replaced() {
    assert_eq!(after(code(0), 60, true), Next::Replace);
    assert_eq!(after(15, 60, true), Next::End);
}
