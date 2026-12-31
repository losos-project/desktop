use super::Kernel;

const fn log() -> &'static str {
    "[   10.100000] old[1]: segfault at 0 ip 00 sp 00 error 4 in old[1000]
[   11.200000] eth0: link is up
[   12.300000] freeciv-gtk4[77]: segfault at 3900000000 ip 00 sp 00 error 4 in libc.so.6[1000]
[   12.300100] Code: ff ff 48
[   13.400000] traps: sonar[78] general protection fault ip:0 sp:0 error:0 in libc.so.6[1000]"
}

#[test]
fn only_what_crashed_since_then_is_said() {
    let then = Kernel(Some("[   11.200000] eth0: link is up".into()));
    let crashes = then.crashes_in(log());
    assert_eq!(crashes.len(), 2);
    assert!(crashes[0].starts_with("The kernel: freeciv-gtk4[77]: segfault at 3900000000"));
    assert!(crashes[1].contains("sonar[78]"));
}

#[test]
fn a_quiet_kernel_says_nothing() {
    let now = Kernel(log().lines().last().map(str::to_owned));
    assert_eq!(now.crashes_in(log()), Vec::<String>::new());
}
