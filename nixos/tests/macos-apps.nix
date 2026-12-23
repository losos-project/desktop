# macOS app support's setup (macos-apps.nix, docs/macos-apps.md) in a real
# session of derisk's, on a computer that is not a Mac: a card says what
# Apple's licence allows, Cancel fetches nothing, and going on is asked for
# once.
#
# Nothing of macOS is here. Podman and podman-compose are stand-ins that
# write down what they were asked, so the test ends where the container
# would start.
#
# cage stands in for a seat and a login, as in skydive.nix.
{ lib, ... }:

{
  name = "losos-desktop-macos-apps";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
      compose = pkgs.writeShellScriptBin "podman-compose" ''
        echo "$@" >> /tmp/composed
      '';
      # No container is there, before or after.
      podman = pkgs.writeShellScriptBin "podman" ''
        [ "$1" != port ] || echo "8006/tcp -> 127.0.0.1:8006"
      '';
      support = pkgs.macos-app-support.override { podman-compose = compose; };
      # One request to derisk's socket, its answer printed.
      ask = pkgs.writers.writePython3Bin "ask-derisk" { } ''
        import socket
        import sys

        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as derisk:
            derisk.settimeout(60)
            derisk.connect("/run/user/1000/derisk/agent.sock")
            derisk.sendall(sys.argv[1].encode() + b"\n")
            print(derisk.makefile().readline())
      '';
    in
    {
      nixpkgs.overlays = [ (import ../pkgs) ];

      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
      };
      services.cage = {
        enable = true;
        user = "alice";
        program = "${lib.getExe pkgs.derisk} session";
        environment.WLR_RENDERER = "pixman";
      };
      environment.systemPackages = [
        ask
        podman
        support.setup
      ];
      # The setup only asks whether it may use KVM.
      systemd.tmpfiles.rules = [ "f /dev/kvm 0666 root root -" ];

      virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 3072;
      virtualisation.cores = 2;
    };

  testScript = ''
    import json
    import shlex

    ACCEPTED = "/home/alice/.local/state/macos-app-support/not-a-mac-accepted"
    SETUP = "pgrep -u alice -f macos-app-support-setup"


    def derisk(method, **params):
        request = json.dumps({"method": method, **params})
        answer = machine.succeed(f"runuser -u alice -- ask-derisk {shlex.quote(request)}")
        return json.loads(answer)


    def set_up():
        machine.succeed(
            "systemd-run --uid=alice --setenv=XDG_RUNTIME_DIR=/run/user/1000"
            " --setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"
            " --setenv=HOME=/home/alice --setenv=PATH=/run/current-system/sw/bin"
            " macos-app-support-setup"
        )


    def press(name):
        def shown(_last):
            return bool(derisk("find", role="button", name=name)["result"])

        retry(shown, timeout_seconds=300)
        machine.sleep(5)
        machine.screenshot(name.lower().replace(" ", "-"))
        print(derisk("find", role="button", name=name))
        element = derisk("find", role="button", name=name)["result"][0]
        print(derisk("act", element=element["id"], action="click"))


    # Without KVM everything takes minutes, and cage can start before udev has
    # given the display to the seat, so it is started again after that.
    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_until_succeeds(
        "runuser -u alice -- ask-derisk '{\"method\": \"tree\"}' | grep -q '\"ok\":true'", timeout=900
    )

    with subtest("Cancel leaves everything as it was"):
        set_up()
        press("Cancel")
        machine.wait_until_fails(SETUP, timeout=120)
        machine.fail("test -e /tmp/composed", f"test -e {ACCEPTED}")

    with subtest("Set up anyway starts the container"):
        set_up()
        press("Set up anyway")
        machine.wait_until_succeeds("grep -q 'up --detach' /tmp/composed", timeout=120)
        machine.succeed(f"test -e {ACCEPTED}")
        machine.wait_until_fails(SETUP, timeout=120)

    with subtest("it is not asked again"):
        machine.succeed("rm /tmp/composed")
        set_up()
        machine.wait_until_succeeds("grep -q 'up --detach' /tmp/composed", timeout=120)
  '';
}
