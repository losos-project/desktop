# Flatpak as the image has it (flatpak-apps.nix, docs/app-machines.md): an
# app is installed for the whole system, its launcher opens it in a libkrun
# machine as the person, a homed one with the image's rootless Podman, and
# nothing of the machine is left once it ends. In a terminal or a script it
# behaves as a program on the host does.
#
# An app's machine takes KVM and has no emulation, so opening one needs
# nested KVM, which GitHub's runners give; without it the test stops at the
# launcher. Windows, sound and the portals are tools/app-machine-test's.
{ ... }:

{
  name = "losos-desktop-flatpak-apps";

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        ../modules/flatpak-apps.nix
        ../modules/libvirt.nix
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

      environment.systemPackages = [ pkgs.util-linux ];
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

    def alice(command):
        return machine.succeed(typed(command), timeout=900)

    def terminal(command):
        """The same, typed in a terminal of 33 rows and 101 columns."""
        sized = f"stty rows 33 cols 101; {command}"
        return typed(f"script -qec {shlex.quote(sized)} /dev/null")

    def shell(script):
        return f"flatpak run --command=sh org.losos.Probe -c {shlex.quote(script)}"

    up = "/home/alice/.var/app/org.losos.Probe/data/up"

    def waiting(seconds):
        """A script that says when it runs: a machine takes 5 s to start, or
        some minutes on a runner that nests it slowly."""
        return f"echo waiting; : > /var/data/up; sleep {seconds}; echo missed"

    def unit(name, seconds, *options):
        """The app as a unit of alice's, once it runs."""
        command = shlex.quote(session + "exec " + shell(waiting(seconds)))
        machine.succeed(shlex.join(["systemd-run", f"--unit={name}", "--uid=alice", *options]) + f" -- bash -lc {command}")
        machine.wait_for_file(up, timeout=900)
        machine.succeed(f"rm {up}", f"systemctl is-active {name}.service")

    def gone():
        """No machine runs, nor anything that ran beside one."""
        machine.wait_until_fails("pgrep -l -u alice 'VM:|conmon|passt|xdg-dbus-proxy'", timeout=30)
        machine.wait_until_fails(typed("podman ps --all --quiet | grep ."), timeout=30)

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("flatpak-flathub.service")
    machine.succeed(
        "NEWPASSWORD=correct-horse homectl create alice --uid=60001 --storage=directory"
        " --enforce-password-policy=no"
    )
    machine.succeed("PASSWORD=correct-horse homectl activate alice")
    machine.succeed("loginctl enable-linger alice")
    machine.wait_for_unit("user@60001.service")

    with subtest("the flatpak on PATH opens apps in machines and is Flatpak for the rest"):
        assert "losos-app-machine" in alice("readlink -f $(command -v flatpak)")
        assert "flathub" in alice("flatpak remotes --system")
        assert "error:" in alice("flatpak install --user nothing.such 2>&1 >/dev/null; test $? = 1")

    with subtest("an installed app's launcher runs that command"):
        machine.succeed(
            "flatpak remote-add --system --no-gpg-verify probe file:///etc/flatpak-probe",
            "flatpak install --system --noninteractive -y probe org.losos.Probe",
        )
        launcher = "/var/lib/flatpak/exports/share/applications/org.losos.Probe.desktop"
        exec_line = machine.succeed(f"grep ^Exec= {launcher}")
        assert exec_line.startswith("Exec=flatpak run "), exec_line

    with subtest("an app's own --help does not open it on the host"):
        _, out = machine.execute(
            typed("flatpak run --command=sh org.losos.Probe -c 'cat /proc/sys/kernel/osrelease' sh --help"),
            timeout=900,
        )
        assert machine.succeed("uname -r").strip() not in out, out

    if machine.execute("test -e /dev/kvm")[0] == 0:
        with subtest("the app runs in a machine of its own"):
            out = alice("/var/lib/flatpak/exports/bin/org.losos.Probe")
            print(out)
            said = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
            assert said["app"] == "1", out
            assert said["uid"] == "60001", out
            assert said["kernel"] != machine.succeed("uname -r").strip(), out
            # libkrun's kernel has a dummy0, which leads nowhere.
            assert set(said["interfaces"].split()) <= {"lo", "dummy0"}, out
            assert said["earlier-runs"] == "0", out

        with subtest("its data outlives the machine, and nothing else does"):
            assert "earlier-runs=1" in alice("/var/lib/flatpak/exports/bin/org.losos.Probe")
            left = alice("ls /run/user/60001/losos-app-machine /run/user/60001/.flatpak || true")
            assert not any(line.isdigit() for line in left.split()), left
            assert alice("podman ps --all --quiet").strip() == ""

        with subtest("pipes and the exit status come back to a script"):
            status, out = machine.execute(
                typed("echo typed | " + shell("read x; echo got $x; exit 5")), timeout=900
            )
            assert (status, out) == (5, "got typed\n"), f"{status}: {out}"

        with subtest("the terminal, its size and Ctrl-C"):
            _, out = machine.execute(
                f"(until test -e {up}; do sleep 1; done; printf '\\003') | "
                + terminal(shell("test -t 0 && test -t 1 && stty size; " + waiting(600))),
                timeout=900,
            )
            assert "33 101" in out and "waiting" in out and "missed" not in out, out
            machine.succeed(f"rm {up}")

        with subtest("interrupted, it takes the machine with it"):
            unit("long", 601)
            # Well before systemd would kill what is left, after 90 seconds.
            machine.succeed("systemctl stop long.service", timeout=30)
            gone()

        with subtest("killed, it does too"):
            # The launcher alone, which leaves the rest for it to have ended.
            unit("killed", 602, "--property=KillMode=process")
            machine.succeed("systemctl kill --kill-whom=main --signal=KILL killed.service")
            gone()
    else:
        print("no nested KVM here: the app was not opened")
  '';
}
