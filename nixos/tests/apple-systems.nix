# iOS app support (apple-systems.nix, docs/apple-systems.md) in a real session
# of derisk's: a card says what Apple's licence allows, and Cancel fetches
# nothing. A system that is set up starts in its own network and sandbox, its
# screen opens in a window, and Stop ends it.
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
      environment.etc."test-system".source = import ./apple-systems { inherit pkgs; };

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
      virtualisation.memorySize = 3072;
      virtualisation.cores = 2;
    };

  testScript = ''
    import json
    import shlex

    DATA = "/home/alice/.local/share/ios-app-support"
    SESSION = (
        "systemd-run --quiet --uid=alice --setenv=XDG_RUNTIME_DIR=/run/user/1000"
        " --setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"
        " --setenv=HOME=/home/alice --setenv=PATH=/run/current-system/sw/bin"
        " --setenv=WAYLAND_DISPLAY=wayland-1"
    )


    def ios(*args):
        return machine.succeed(f"{SESSION} --pipe --wait ios-app-support {shlex.join(args)}")


    def state():
        return json.loads(ios("status"))["state"]


    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_for_file("/run/user/1000/derisk/agent.sock", timeout=900)

    with subtest("Cancel leaves everything as it was"):
        assert state() == "new", state()
        ios("setup")
        machine.wait_until_succeeds("pgrep -u alice notify-send", timeout=120)
        machine.sleep(5)
        machine.screenshot("licence")
        machine.succeed("pkill -u alice notify-send")
        retry(lambda _: state() == "failed", timeout_seconds=120)
        machine.fail(f"ls {DATA}/firmware/* {DATA}/root")

    with subtest("A system starts in a network and a sandbox of its own"):
        machine.succeed(
            f"rm -rf {DATA}",
            f"runuser -u alice -- cp -rL /etc/test-system {DATA}",
            f"chmod -R u+w {DATA}",
        )
        assert state() == "off", state()
        ios("start")
        assert state() == "running", state()
        log = "journalctl --user-unit apple-system@ios.service _UID=1000"
        machine.wait_until_succeeds(f"{log} | grep -q 'test program: drawing'", timeout=300)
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
  '';
}
