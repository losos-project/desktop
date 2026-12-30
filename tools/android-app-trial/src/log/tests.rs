use super::*;

#[test]
fn a_crash_of_the_phones_own_parts_is_not_the_apps() {
    let log = Log("\
F/DEBUG   (10720): *** ***
F/DEBUG   (10720): Cmdline: /vendor/bin/hw/android.hardware.uwb-service
I/ActivityManager(  620): Start proc 15200:org.example.app/u0a205 for next-top-activity
E/other   (  700): no matter
E/guard   (15200): error 02
I/ActivityManager(  620): Process org.example.app (pid 15200) has died: fg TOP
"
    .to_owned());
    let said = log.about("org.example.app");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].ends_with("has died: fg TOP"));
    assert!(said[1].ends_with("error 02"));
}

#[test]
fn the_apps_own_crash_is_kept_whole() {
    let log = Log("\
F/DEBUG   ( 9): *** ***
F/DEBUG   ( 9): Cmdline: org.example.app
F/DEBUG   ( 9): signal 11
"
    .to_owned());
    assert_eq!(log.about("org.example.app").len(), 3);
}
