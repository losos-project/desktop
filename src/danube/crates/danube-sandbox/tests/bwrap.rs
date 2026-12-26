//! What `Plan::from_bwrap_args` makes of WebKit's bwrap options.

use danube_sandbox::{Access, Error, Op, Plan, Unshare};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[test]
fn reads_webkits_options() {
    let plan = Plan::from_bwrap_args(args(&[
        "--die-with-parent",
        "--unshare-pid",
        "--unshare-net",
        "--ro-bind",
        "/nix/store",
        "/nix/store",
        "--dev-bind-try",
        "/dev/dri",
        "/dev/dri",
        "--symlink",
        "usr/lib",
        "/lib",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--setenv",
        "A",
        "1",
        "--unsetenv",
        "B",
        "--",
        "/bin/WebKitWebProcess",
        "7",
    ]))
    .unwrap();
    assert_eq!(plan.unshare, vec![Unshare::Pid, Unshare::Net]);
    assert_eq!(plan.program, args(&["/bin/WebKitWebProcess", "7"]));
    assert_eq!(
        plan.ops[1],
        Op::Bind {
            src: "/dev/dri".into(),
            dest: "/dev/dri".into(),
            ro: false,
            dev: true,
            optional: true
        }
    );
    assert_eq!(
        plan.env,
        vec![("A".into(), Some("1".into())), ("B".into(), None)]
    );
    // Read and run anything in there; write only to the GPU and /dev.
    assert_eq!(
        plan.landlock,
        vec![
            ("/".into(), Access::Read),
            ("/dev/dri".into(), Access::Device),
            ("/dev".into(), Access::Device),
        ]
    );
}

#[test]
fn refuses_what_it_does_not_implement() {
    assert!(matches!(
        Plan::from_bwrap_args(args(&["--cap-add", "ALL", "--", "x"])),
        Err(Error::Unknown(_))
    ));
    assert!(matches!(
        Plan::from_bwrap_args(args(&["--unshare-pid"])),
        Err(Error::NoProgram)
    ));
}
