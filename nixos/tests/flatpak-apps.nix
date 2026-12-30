# Flatpak as the image has it (flatpak-apps.nix, docs/app-machines.md): an
# app is installed for the whole system, its launcher opens it in a libkrun
# machine as the person, a homed one with the image's rootless Podman, and
# nothing of the machine is left once it ends. Flathub's catalogue is fetched
# once there is a network (flathub-catalogue.nix). FlatPark is the
# alternative remote, with its catalogue fetched on its own.
#
# An app's machine takes KVM and has no emulation, so opening one needs
# nested KVM, which GitHub's runners give; without it the test stops at the
# launcher. A nested machine takes 18 s to start on an Intel runner and up to
# eleven minutes on an AMD one, so the test starts only two. What does not
# depend on the image is tools/app-machine-test's, where one takes seconds:
# windows, the portals, what an app does with sound, and an app in a script or
# a terminal. The sound server for apps is tried here.
{ ... }:

{
  name = "losos-desktop-flatpak-apps";

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        ../modules/flatpak-apps.nix
        ../modules/hypervisor.nix
        ../modules/windows-apps.nix
      ];
      nixpkgs.overlays = [
        (import ../pkgs)
        # Podman's setup is what this takes from windows-apps.nix. The app
        # beside it would be most of an hour's building.
        (_: prev: {
          windows-app-support = prev.hello // {
            setup = prev.hello;
          };
        })
      ];

      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };

      # People as the image has them (windows-apps.nix, the test).
      services.homed.enable = true;
      systemd.sysusers.enable = true;
      users.mutableUsers = false;

      services.pipewire = {
        enable = true;
        pulse.enable = true;
      };
      environment.systemPackages = [
        pkgs.pulseaudio
        pkgs.util-linux
      ];
      environment.etc."flatpak-probe".source = pkgs.callPackage ./flatpak-probe.nix { };
      virtualisation = {
        cores = 2;
        diskSize = 4096;
        memorySize = 4096;
      };
    };

  testScript = ''
    import shlex

    runtime = "/run/user/60001"
    session = f"export XDG_RUNTIME_DIR={runtime} DBUS_SESSION_BUS_ADDRESS=unix:path={runtime}/bus; "

    def typed(command):
        return f"su -l alice -c {shlex.quote(session + command)}"

    # The slowest start seen took 657 s, and two of these fit CI's job.
    start_limit = 1200

    def alice(command):
        return machine.succeed(typed(command), timeout=start_limit)

    data = "/home/alice/.var/app/org.losos.Probe/data"

    def gone():
        """No machine runs, nor anything that ran beside one."""
        machine.wait_until_fails("pgrep -l -u alice 'VM:|conmon|passt|xdg-dbus-proxy'", timeout=30)
        machine.wait_until_fails(typed("podman ps --all --quiet | grep ."), timeout=30)

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("flatpak-flathub.service")
    machine.wait_for_unit("flatpak-flatpark.service")
    machine.succeed(
        "NEWPASSWORD=correct-horse homectl create alice --uid=60001 --storage=directory"
        " --enforce-password-policy=no"
    )
    machine.succeed("PASSWORD=correct-horse homectl activate alice")
    machine.succeed("loginctl enable-linger alice")
    machine.wait_for_unit("user@60001.service")

    with subtest("the flatpak on PATH opens apps in machines and is Flatpak for the rest"):
        assert "losos-app-machine" in alice("readlink -f $(command -v flatpak)")
        remotes = alice("flatpak remotes --system --columns=name,prio")
        assert "flathub" in remotes
        assert "flatpark" in remotes
        assert "error:" in alice("flatpak install --user nothing.such 2>&1 >/dev/null; test $? = 1")

    with subtest("Flathub's catalogue waits for a network, and is no failed unit meanwhile"):
        # There is no Flathub here, so a folder takes its place later.
        catalogue = "flatpak-flathub-catalogue.service"
        park = "flatpak-flatpark-catalogue.service"
        machine.succeed("systemctl is-active flatpak-flathub-catalogue.timer", f"systemctl start {catalogue}")
        machine.succeed("systemctl is-active flatpak-flatpark-catalogue.timer", f"systemctl start {park}")
        machine.wait_until_succeeds(f"journalctl -u {catalogue} | grep 'error: '", timeout=120)
        machine.succeed(f"systemctl is-active {catalogue}", f"systemctl is-active {park}")
        machine.succeed(
            "cp -rL /etc/flatpak-probe /var/lib/stand-in && chmod -R u+w /var/lib/stand-in",
            "flatpak build-update-repo /var/lib/stand-in",
            "flatpak remote-modify --system --no-gpg-verify --url=file:///var/lib/stand-in flathub",
        )
        # What a download the Store could not finish leaves, a day later.
        broken = "/var/lib/flatpak/repo/tmp/flatpak-cache-BROKEN"
        machine.succeed(
            f"install -d -m 700 -o flatpak {broken} && install -m 600 -o flatpak /dev/null {broken}/part",
            f"touch -d '2 days ago' {broken}",
        )
        machine.wait_until_succeeds("test -e /var/lib/flatpak/appstream/flathub/x86_64/active", timeout=300)
        machine.fail(f"test -e {broken}")
        machine.wait_until_fails(f"systemctl is-active {catalogue}", timeout=60)
        # FlatPark is its own unit: still trying, and no failed unit.
        machine.succeed(f"systemctl is-active {park}")
        machine.fail("test -e /var/lib/flatpak/appstream/flatpark")

    with subtest("a disabled Flathub is not waited for"):
        machine.succeed("flatpak remote-modify --system --disable flathub", f"systemctl start {catalogue}")
        machine.wait_until_fails(f"systemctl is-active {catalogue}", timeout=60)

    with subtest("an installed app's launcher runs that command"):
        machine.succeed(
            "flatpak remote-add --system --no-gpg-verify probe file:///etc/flatpak-probe",
            "flatpak install --system --noninteractive -y probe org.losos.Probe",
        )
        launcher = "/var/lib/flatpak/exports/share/applications/org.losos.Probe.desktop"
        exec_line = machine.succeed(f"grep ^Exec= {launcher}")
        assert exec_line.startswith("Exec=flatpak run "), exec_line

    with subtest("apps' sound server plays, and does nothing else for them"):
        # A computer without a card has the null sink of the person's server.
        alice("pactl info")
        server = f"PULSE_SERVER=unix:{runtime}/losos-app-machine/sound timeout 60 "
        written = "/home/alice/written"
        alice(f"head -c 200000 /dev/zero | {server} pacat --raw --property=debug.wav-path={written}")
        machine.fail(f"test -e {written}")
        assert "denied" in alice(server + "pactl load-module module-null-sink 2>&1 || true")
        assert alice(server + "pactl list clients short | wc -l").strip() == "1"

    if machine.execute("test -e /dev/kvm")[0] == 0:
        with subtest("the app runs in a machine of its own"):
            out = alice("/var/lib/flatpak/exports/bin/org.losos.Probe")
            print(out)
            said = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
            assert "app" in said, out
            assert said["app"] == "1", out
            assert said["uid"] == "60001", out
            assert said["kernel"] != machine.succeed("uname -r").strip(), out
            # libkrun's kernel has a dummy0, which leads nowhere.
            assert set(said["interfaces"].split()) <= {"lo", "dummy0"}, out
            assert said["earlier-runs"] == "0", out

        with subtest("the Flatpak portal answers on the app's session bus"):
            version = alice("flatpak run --command=portal-version org.losos.Probe").strip()
            print(version)
            assert version.isdigit() and int(version) >= 1, version

        with subtest("nothing of the machine outlives it"):
            left = alice("ls /run/user/60001/losos-app-machine /run/user/60001/.flatpak || true")
            assert not any(line.isdigit() for line in left.split()), left
            assert alice("podman ps --all --quiet").strip() == ""

        with subtest("the app's data does, and the next machine has it"):
            script = "wc -l < /var/data/runs > /var/data/seen; : > /var/data/up; sleep 1500"
            opens = f"exec flatpak run --command=sh org.losos.Probe -c {shlex.quote(script)}"
            machine.succeed(f"systemd-run --unit=long --uid=alice -- bash -lc {shlex.quote(session + opens)}")
            machine.wait_for_file(f"{data}/up", timeout=start_limit)
            assert machine.succeed(f"cat {data}/seen").strip() == "1"

        with subtest("interrupted, it takes the machine with it"):
            machine.succeed("systemctl is-active long.service")
            # Well before systemd would kill what is left, after 90 seconds.
            machine.succeed("systemctl stop long.service", timeout=30)
            gone()
    else:
        print("no nested KVM here: the app was not opened")
  '';
}
