# The launcher gives an app on Firefox's engine what it needs to hand its menu
# bar to the desktop (src/losos-app-machine/src/menus.rs): this one gets it
# once it has the engine's files.
def in_app(command):
    return alice(f"flatpak run --command=sh org.losos.Probe -c {shlex.quote(command)}")

with subtest("an app on Firefox's engine is told to hand its menus over"):
    installed = machine.succeed("flatpak info --show-location org.losos.Probe").strip()
    given = "/app/etc/probe"
    assert in_app("test -e /app/etc || echo none").strip() == "none"
    machine.succeed(
        f"mkdir -p {installed}/files/lib/probe {installed}/files/etc/default",
        f"touch {installed}/files/lib/probe/libxul.so",
        f"printf '[App]\\nName=Probe\\n' > {installed}/files/lib/probe/application.ini",
        f"echo its-own > {installed}/files/etc/default/probe",
    )
    settings = in_app(f"cat {given}/defaults/pref/*")
    assert 'pref("widget.gtk.global-menu.enabled", true);' in settings, settings
    assert in_app("echo $LD_LIBRARY_PATH").strip().endswith(f"{given}/lib")
    in_app(f"cat {given}/lib/libdbusmenu-gtk3.so.4 > /dev/null")
    assert in_app("cat /app/etc/default/probe").strip() == "its-own"
    # Only the app saw it, and only for that run.
    machine.fail(f"test -e {installed}/files/etc/probe")
    # Settings that the app came with are left alone.
    machine.succeed(
        f"mkdir {installed}/files/etc/probe",
        f"echo its-own > {installed}/files/etc/probe/settings",
    )
    assert in_app(f"ls {given}").strip() == "settings"
    machine.succeed(f"rm -r {installed}/files/lib/probe {installed}/files/etc")
