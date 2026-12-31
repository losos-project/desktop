import shlex

session = "export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus DISPLAY=:9; "
home = "/home/alice"
desk = f"{home}/desk"
samples = "/etc/samples"


def as_alice(command):
    return f"su -l alice -c {shlex.quote(session + command)}"


def lines(name):
    return machine.succeed(f"cat {desk}/{name} 2>/dev/null || true").splitlines()


def begin(answer, **states):
    """Nothing asked, told or said yet, and the person's answer to come."""
    machine.succeed(f"cd {desk} && rm -f asked told said given ios.ipa answer state-*")
    if answer is not None:
        machine.succeed(f"echo {answer} > {desk}/answer")
    for name, state in states.items():
        machine.succeed(f"echo '{state}' > {desk}/state-{name}; chown alice {desk}/state-{name}")


def open_file(name, works=True):
    """As Files does it: xdg-open finds the program by the file's type."""
    run = machine.succeed if works else machine.fail
    print(run(as_alice(f"xdg-open {samples}/{name} 2>&1")))


def given(name):
    machine.succeed(f"cmp {desk}/given {samples}/{name}")
    machine.succeed(f"rmdir {home}/.cache/losos-packages")


machine.wait_for_unit("multi-user.target")
machine.wait_for_unit("user@1000.service")
machine.wait_until_succeeds(as_alice("busctl --user status org.freedesktop.Notifications"))
machine.wait_until_succeeds(
    as_alice("busctl --user status org.freedesktop.impl.portal.desktop.losos")
)

with subtest("every package has the portal for its type, and other files do not"):
    for name in machine.succeed(f"ls {samples}").split():
        kind = machine.succeed(as_alice(f"xdg-mime query filetype {samples}/{name}")).strip()
        program = machine.succeed(as_alice(f"xdg-mime query default {kind}")).strip()
        print(name, kind, program)
        is_package = name not in ("letters.zip", "system.iso", "trip.iso")
        assert (program == "losos-packages-open.desktop") == is_package, name
    assert "inode/directory" in machine.succeed(as_alice("xdg-mime query filetype /etc"))
    for name, kind in {
        "chess.ipa": "application/x-ios-app",
        "parts.xapk": "application/vnd.losos.android-parts+zip",
    }.items():
        guess = f"gio info -a standard::fast-content-type {samples}/{name}"
        assert kind in machine.succeed(as_alice(guess)), name

with subtest("Windows and macOS open what is for them"):
    for name, system, words in [
        ("setup.exe", "windows", "a Windows program"),
        ("office.msi", "windows", "a Windows installer"),
        ("store.msix", "windows", "a Windows installer"),
        ("office.iso", "windows", "a disc with"),
        ("tidy.dmg", "macos", "a Mac disk image"),
        ("tidy.pkg", "macos", "a Mac installer"),
        ("tidy.zip", "macos", "a Mac app"),
    ]:
        begin(0)
        open_file(name)
        shown = {"windows": "Windows", "macos": "macOS"}[system]
        asks = lines("asked")
        assert len(asks) == 1 and f"Open “{name}” in {shown}?" in asks[0] and words in asks[0], asks
        machine.wait_until_succeeds(f"grep -qx '{system} show' {desk}/told", timeout=30)
        told = lines("told")
        assert told[0] == f"{system} start" and told[1].startswith(f"{system} send "), told
        assert told[1].endswith(f"/{name}"), told
        given(name)

with subtest("Android is set up first, and says so"):
    begin(0, android='{"state":"new"}')
    open_file("notes.apk")
    asks = machine.succeed(f"cat {desk}/asked")
    assert "Install “notes.apk” in Android?" in asks and "Android is not set up yet" in asks, asks
    told = lines("told")
    assert told[0] == "android setup" and told[1].startswith("android install --open "), told
    assert lines("said")[0].startswith("Android is starting|"), lines("said")
    given("notes.apk")

with subtest("Ubuntu and Fedora install what is for them, and say so"):
    for name, system, shown in [
        ("tool.deb", "ubuntu", "Ubuntu"),
        ("tool.rpm", "fedora", "Fedora"),
    ]:
        begin(0, **{system: '{"state":"new"}'})
        open_file(name)
        asks = machine.succeed(f"cat {desk}/asked")
        assert f"Install “{name}” in {shown}?" in asks and "not set up yet" in asks, asks
        told = lines("told")
        assert told[0] == f"{system} setup" and told[1].startswith(f"{system} install "), told
        assert len(told) == 2 and told[1].endswith(f"/{name}"), told
        assert f"“{name}” is installed|" in lines("said")[1], lines("said")
        given(name)

with subtest("a no and a closed dialog leave every system alone"):
    for answer in (1, 2):
        begin(answer)
        machine.fail(as_alice(f"losos-packages open {samples}/setup.exe"))
        assert len(lines("asked")) == 1 and not lines("told") and not lines("said")

with subtest("a program that is called a picture is still a program, and is named so"):
    begin(0)
    open_file("holiday.jpg")
    assert "It is a Windows program." in lines("asked")[0], lines("asked")
    assert lines("told")[1].endswith("/holiday.jpg.exe"), lines("told")

with subtest("what no system here opens is said, and nobody is asked"):
    for name, words in {
        "part.dll": "does not open by itself",
        "arm.exe": "another kind of processor",
        "parts.xapk": "several parts",
        "tool.AppImage": "an AppImage",
        "tool.snap": "a Snap package",
        "letters.zip": "not a package that LosOS knows",
    }.items():
        begin(0)
        machine.fail(as_alice(f"losos-packages open {samples}/{name}"))
        said = lines("said")
        assert len(said) == 1 and f"“{name}” did not open|" in said[0] and words in said[0], said
        assert said[0].endswith("|0"), f"it goes away by itself: {said}"
        assert not lines("asked") and not lines("told")
    begin(0, macos='{"state":"running","system":"puredarwin"}')
    machine.fail(as_alice(f"losos-packages open {samples}/tidy.dmg"))
    assert "PureDarwin" in lines("said")[0] and not lines("asked"), lines("said")

with subtest("a system that fails says why"):
    begin(0, windows='{"state":"unsupported","detail":"This computer has no KVM."}')
    machine.fail(as_alice(f"losos-packages open {samples}/setup.exe"))
    assert "This computer has no KVM." in lines("said")[0], lines("said")

with subtest("iOS gets the app, in the system that runs a program of ours"):
    data = f"{home}/.local/share/ios-app-support"
    machine.succeed(
        f"rm -rf {data}/root; mkdir -p {data}; cp -rL /etc/test-system/* {data}/",
        f"mkdir -p {data}/root/private/var/tmp; chown -R alice {data}; chmod -R u+w {data}",
    )
    begin(0)
    open_file("chess.ipa")
    assert "Install “chess.ipa” in iOS?" in lines("asked")[0], lines("asked")
    machine.succeed(f"cmp {desk}/ios.ipa {samples}/chess.ipa")
    machine.succeed(as_alice("systemctl --user is-active apple-system@ios"))
    machine.succeed(as_alice("ios-app-support stop"))

with subtest("an app for Apple TV is for tvOS"):
    begin(1)
    machine.fail(as_alice(f"losos-packages open {samples}/show.ipa"))
    asks = machine.succeed(f"cat {desk}/asked")
    assert "Install “show.ipa” in tvOS?" in asks and "an app for Apple TV" in asks, asks

with subtest("a Flatpak app installs from a file"):
    machine.succeed(
        as_alice("flatpak remote-add --user --no-gpg-verify probe file:///etc/flatpak-probe")
    )
    begin(0)
    open_file("probe.flatpak")
    assert "Install “probe.flatpak”?" in lines("asked")[0], lines("asked")
    assert "“probe.flatpak” is installed|" in lines("said")[0], lines("said")
    assert "org.losos.Probe" in machine.succeed(as_alice("flatpak list --user --app"))

own = f"{home}/.var/app/org.losos.Probe/data"
package = machine.succeed("readlink -f /run/current-system/sw/bin/losos-packages").strip()
inside = f"flatpak run --filesystem=/nix/store:ro --command={package} org.losos.Probe open"

with subtest("the same app from a store takes its place"):
    # An app from a file opens in a container, which no open file can leave, so
    # it can't ask (docs/app-machines.md; losos-app-machine's own tests).
    store = "flatpak install --user --noninteractive -y --reinstall probe org.losos.Probe"
    machine.succeed(as_alice(store))
    origin = machine.succeed(as_alice("flatpak info --user --show-origin org.losos.Probe"))
    assert origin.strip() == "probe", origin

with subtest("an app in the sandbox asks, is named, and has one question at a time"):
    machine.succeed(as_alice(f"mkdir -p {own}; cp {samples}/notes.apk {own}/"))
    begin(0)
    machine.succeed(as_alice(f"{inside} {own}/notes.apk"))
    asks = machine.succeed(f"cat {desk}/asked")
    assert "Probe (org.losos.Probe) asks for this." in asks, asks
    given("notes.apk")

    begin(None)
    machine.succeed(f"systemd-run --unit=waits {as_alice(f'{inside} {own}/notes.apk')}")
    machine.wait_for_file(f"{desk}/asked")
    error = machine.fail(as_alice(f"{inside} {own}/notes.apk 2>&1"))
    assert "busy" in error, error

with subtest("its dialog closes when the app is gone, and nothing is installed"):
    machine.succeed(as_alice("flatpak kill org.losos.Probe"))
    machine.wait_until_succeeds(f"grep -q '|closed$' {desk}/asked", timeout=30)
    assert not lines("told"), lines("told")
