# Flatpak as the image has it (flatpak-apps.nix, docs/app-machines.md): an
# app is installed for the whole system, and its launcher opens it as the
# person, a homed one: under Flatpak's own sandbox, and then in a libkrun
# machine with the image's rootless Podman. Nothing of either is left once it
# ends. Flathub's catalogue is fetched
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

let
  # network.nix's mDNS, with networkd in NetworkManager's place as in
  # losos-boxes.nix.
  nearby = {
    networking.useNetworkd = true;
    systemd.network.networks."40-eth1".networkConfig.MulticastDNS = true;
    services.resolved = {
      enable = true;
      settings.Resolve.MulticastDNS = true;
    };
    networking.firewall.allowedUDPPorts = [ 5353 ];
  };
in
{
  name = "losos-desktop-flatpak-apps";

  node.pkgsReadOnly = false;

  # What a LosOS box says of itself on its network.
  nodes.box = {
    imports = [ nearby ];
    environment.etc."systemd/dnssd/losos.dnssd".text = ''
      [Service]
      Name=%H
      Type=_losos._tcp
      Port=80
      TxtText=version=v0
    '';
  };

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        nearby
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

  testScript = { nodes, ... }: ''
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

    with subtest("the flatpak on PATH opens apps apart and is Flatpak for the rest"):
        assert "losos-app-machine" in alice("readlink -f $(command -v flatpak)")
        remotes = alice("flatpak remotes --system --columns=name,prio")
        assert "flathub" in remotes
        assert "flatpark" in remotes
        assert "error:" in alice("flatpak install --user nothing.such 2>&1 >/dev/null; test $? = 1")

    ${builtins.readFile ./flatpak/catalogue.py}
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

    def opened():
        out = alice("/var/lib/flatpak/exports/bin/org.losos.Probe")
        print(out)
        said = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
        assert said.get("app") == "1", out
        assert said["uid"] == "60001", out
        return said

    def portal():
        version = alice("flatpak run --command=portal-version org.losos.Probe").strip()
        assert version.isdigit() and int(version) >= 1, version

    def nothing_left():
        # Flatpak clears its own folders away the next time it looks.
        left = "ls /run/user/60001/losos-app-machine /run/user/60001/.flatpak | grep '^[0-9]'"
        machine.wait_until_fails(typed(f"flatpak ps >&2; {left}"), timeout=30)

    kernel = machine.succeed("uname -r").strip()

    with subtest("the app runs under Flatpak's sandbox, in the unit it was started in"):
        said = opened()
        assert said["kernel"] == kernel, said
        assert said["earlier-runs"] == "0", said
        portal()
        nothing_left()
        path = "flatpak-for-portal"
        assert path in alice("systemctl --user show flatpak-portal.service --property=Environment")
        machine.succeed(
            f"systemd-run --unit=direct --uid=alice -- bash -lc"
            f" {shlex.quote(session + 'exec flatpak run --command=sleep org.losos.Probe 1500')}"
        )
        machine.wait_until_succeeds("grep -q direct.service /proc/$(pgrep -xo sleep -u alice)/cgroup", timeout=60)
        machine.succeed("systemctl stop direct.service", timeout=30)
        gone()

    with subtest("an app that may use the network finds a box on it, and no other app does"):
        box.wait_for_unit("systemd-resolved.service")
        machine.wait_until_succeeds("resolvectl query -p mdns --type=PTR _losos._tcp.local", timeout=120)
        address = "${nodes.box.networking.primaryIPAddress}"
        asks = f"flatpak run %s --command=nearby org.losos.Probe {address}"
        said = alice(asks % "--share=network")
        assert "found=1" in said, said
        said = alice(asks % "--unshare=network")
        assert "answers=0" in said, said

    alice("flatpak override --user --env=LOSOS_APP_MACHINE=1")
    if machine.execute("test -e /dev/kvm")[0] == 0:
        with subtest("the app runs in a machine of its own"):
            said = opened()
            assert said["kernel"] != kernel, said
            # libkrun's kernel has a dummy0, which leads nowhere.
            assert set(said["interfaces"].split()) <= {"lo", "dummy0"}, said
            assert said["earlier-runs"] == "1", said

        with subtest("the Flatpak portal answers on the app's session bus"):
            portal()

        with subtest("nothing of the machine outlives it"):
            nothing_left()
            assert alice("podman ps --all --quiet").strip() == ""

        with subtest("the app's data does, and the next machine has it"):
            script = "wc -l < /var/data/runs > /var/data/seen; : > /var/data/up; sleep 1500"
            opens = f"exec flatpak run --command=sh org.losos.Probe -c {shlex.quote(script)}"
            machine.succeed(f"systemd-run --unit=long --uid=alice -- bash -lc {shlex.quote(session + opens)}")
            machine.wait_for_file(f"{data}/up", timeout=start_limit)
            assert machine.succeed(f"cat {data}/seen").strip() == "2"

        with subtest("interrupted, it takes the machine with it"):
            machine.succeed("systemctl is-active long.service")
            # Well before systemd would kill what is left, after 90 seconds.
            machine.succeed("systemctl stop long.service", timeout=30)
            gone()
    else:
        print("no nested KVM here: the app was not opened")
  '';
}
