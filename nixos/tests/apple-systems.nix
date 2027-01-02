# iOS app support (apple-systems.nix, docs/apple-systems.md) in a real session
# of derisk's: a card says what Apple's licence allows, and Cancel fetches
# nothing, on the card or on the system's page. A system that is set up starts in its own network and sandbox, its
# screen opens in a window, and Stop ends it. tvOS and macOS start beside their
# graphics host, which draws with the processor here.
#
# Nothing of Apple's is here. The setup ends where the download would start,
# and the system is a program of our own that calls Apple's kernel and draws
# on its display (apple-systems/program.c).
{ lib, ... }:

{
  name = "losos-desktop-apple-systems";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/apple-systems.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      environment.etc = {
        "test-system".source = import ./apple-systems { inherit pkgs; };
        "test-tv".source = import ./apple-systems {
          inherit pkgs;
          device = "AppleTV14,1";
        };
        "test-mac".source = import ./apple-systems {
          inherit pkgs;
          device = "MacBookAir10,1";
        };
      };

      # Says when the session shows cards.
      environment.systemPackages = [ pkgs.libnotify ];

      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
      };
      services.cage = {
        enable = true;
        user = "alice";
        program = "${lib.getExe pkgs.derisk} session --execute";
        environment.WLR_RENDERER = "pixman";
      };

      virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 4096;
      virtualisation.cores = 2;
    };

  testScript = ''
    import json
    import shlex

    SHARE = "/home/alice/.local/share"
    DATA = f"{SHARE}/ios-app-support"
    SESSION = (
        "systemd-run --quiet --uid=alice --setenv=XDG_RUNTIME_DIR=/run/user/1000"
        " --setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"
        " --setenv=HOME=/home/alice --setenv=PATH=/run/current-system/sw/bin"
        " --setenv=WAYLAND_DISPLAY=wayland-1"
    )


    def support(system, *args):
        program = f"{system}-app-support {shlex.join(args)}"
        return machine.succeed(f"{SESSION} --pipe --wait {program}")


    def ios(*args):
        return support("ios", *args)


    def status(system="ios"):
        return json.loads(support(system, "status"))


    def state(system="ios"):
        return status(system)["state"]


    def ask():
        ios("setup")
        machine.wait_until_succeeds("pgrep -u alice notify-send", timeout=120)
        machine.sleep(5)


    def place(source, data):
        machine.succeed(
            f"rm -rf {data}",
            f"runuser -u alice -- cp -rL {source} {data}",
            f"chmod -R u+w {data}",
        )


    def wait_until_it_draws(system):
        log = f"journalctl _SYSTEMD_USER_UNIT=apple-system@{system}.service _UID=1000"
        machine.wait_until_succeeds(f"{log} | grep -q 'test program: drawing'", timeout=300)
        return log


    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_for_file("/run/user/1000/derisk/agent.sock", timeout=900)
    machine.wait_for_file("/run/user/1000/wayland-1", timeout=900)
    # Both files can be the ended session's. The name it shows cards under is
    # only there while it runs, and a card shown before that is lost.
    machine.wait_until_succeeds(
        f"{SESSION} --pipe --wait busctl --user status org.freedesktop.Notifications",
        timeout=900,
    )

    # It answers only once it draws, and notify-send gives up before that.
    machine.wait_until_succeeds(f"{SESSION} --pipe --wait notify-send ready", timeout=900)

    with subtest("Cancel leaves everything as it was"):
        assert state() == "new", state()
        ask()
        machine.screenshot("licence")
        machine.succeed("pkill -u alice notify-send")
        retry(lambda _: state() == "new", timeout_seconds=120)
        machine.fail(f"ls {DATA}/firmware/* {DATA}/root")

    with subtest("Its page asks the same, and its Cancel closes the card"):
        ask()
        waiting = status()
        assert waiting["state"] == "setting-up", waiting
        assert [answer["id"] for answer in waiting["question"]["answers"]] == ["yes"], waiting
        ios("answer", "no")
        machine.wait_until_fails("pgrep -u alice notify-send", timeout=120)
        retry(lambda _: state() == "new", timeout_seconds=120)
        machine.fail(f"ls {DATA}/firmware/* {DATA}/root")

    with subtest("A system starts in a network and a sandbox of its own"):
        place("/etc/test-system", DATA)
        assert state() == "off", state()
        ios("start")
        assert state() == "running", state()
        wait_until_it_draws("ios")
        network = "nsenter --net --target $(pgrep -u alice -f launchd | tail -1) ip -4 address"
        machine.succeed(f"{network} | grep -q 10.0.2.15", f"{network} | grep -q 10.7.0.1")

    with subtest("Its screen opens in a window, and Stop ends it"):
        machine.succeed(f"{SESSION} --unit=screen ios-app-support screen")
        machine.sleep(20)
        machine.succeed("systemctl is-active screen.service")
        machine.screenshot("screen")
        ios("stop")
        retry(lambda _: state() == "off", timeout_seconds=120)
        machine.fail("pgrep -u alice -f launchd")

    for system, program in [("tvos", "tv"), ("macos-arm64", "mac")]:
        with subtest(f"{system} draws through its graphics host"):
            place(f"/etc/test-{program}", f"{SHARE}/{system}-app-support")
            support(system, "start")
            assert state(system) == "running", state(system)
            log = wait_until_it_draws(system)
            machine.succeed(f"{log} | grep -q 'gpu-host: listening on'", "pgrep -u alice gpu-host")
            machine.succeed(f"{SESSION} --unit={program} {system}-app-support screen")
            machine.sleep(20)
            machine.succeed(f"systemctl is-active {program}.service")
            machine.screenshot(program)
            support(system, "stop")
            machine.fail("pgrep -u alice gpu-host")
  '';
}
