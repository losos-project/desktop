# macOS app support (macos-apps.nix, docs/macos-apps.md) in a real session
# of derisk's, on a computer that is not a Mac: a card says what Apple's
# licence allows, Cancel fetches nothing, each other answer starts its own
# system, and the question comes once.
#
# Nothing of macOS or PureDarwin is here. Podman, podman-compose and
# puredarwin are stand-ins that write down what they were asked, so the test
# ends where a download would start.
#
# cage stands in for a seat and a login, as in skydive.nix. Only a session
# with --execute shows notifications, which the card is.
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
        echo "$@" >> /tmp/podman
        [ "$1" != port ] || echo "8006/tcp -> 127.0.0.1:8006"
      '';
      puredarwin = pkgs.writeShellScriptBin "puredarwin" ''
        echo "$@" >> /tmp/puredarwin
      '';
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
      imports = [ ../modules/macos-apps.nix ];
      nixpkgs.overlays = [
        (import ../pkgs)
        (_: prev: {
          macos-app-support = prev.macos-app-support.override {
            inherit puredarwin;
            podman-compose = compose;
          };
        })
      ];
      # The module wants the real one there; the stand-in is found first.
      virtualisation.podman.enable = true;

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
      environment.systemPackages = [
        ask
        (lib.hiPrio podman)
      ];
      # As on a PC whose firmware has virtualisation off: /dev/kvm is there
      # and does not open, whatever this runs on.
      boot.blacklistedKernelModules = [
        "kvm_amd"
        "kvm_intel"
      ];
      systemd.tmpfiles.rules = [ "c+ /dev/kvm 0666 root root - 10:232" ];

      virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 3072;
      virtualisation.cores = 2;
    };

  testScript = ''
    import json
    import shlex

    STATE = "/home/alice/.local/state/macos-app-support"
    APP = "pgrep -u alice -f bin/macos-app-support"


    def derisk(method, **params):
        request = json.dumps({"method": method, **params})
        answer = machine.succeed(f"runuser -u alice -- ask-derisk {shlex.quote(request)}")
        return json.loads(answer)


    def launch(*args):
        machine.succeed(
            "systemd-run --uid=alice --setenv=XDG_RUNTIME_DIR=/run/user/1000"
            " --setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"
            " --setenv=HOME=/home/alice --setenv=PATH=/run/current-system/sw/bin"
            f" macos-app-support {' '.join(args)}"
        )


    def press(name, without=None):
        def button(name=name):
            return derisk("find", role="button", name=name)["result"]["elements"]

        retry(lambda _: bool(button()), timeout_seconds=300)
        machine.sleep(5)
        machine.screenshot(name.lower().replace(" ", "-"))
        assert without is None or not button(without)
        assert derisk("act", element=button()[0]["id"], action="click")["ok"]


    # Without KVM everything takes minutes, and cage can start before udev has
    # given the display to the seat, so it is started again after that.
    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_until_succeeds(
        "runuser -u alice -- ask-derisk '{\"method\": \"tree\"}' | grep -q '\"ok\":true'", timeout=900
    )

    # The tour of a first login covers the card and takes its clicks.
    press("Skip tour")

    with subtest("macOS is not offered without KVM, and Cancel leaves everything as it was"):
        machine.succeed("test -c /dev/kvm")
        launch()
        press("Cancel", without="Set up macOS anyway")
        machine.wait_until_fails(APP, timeout=120)
        machine.fail("test -e /tmp/composed", "test -e /tmp/puredarwin", f"test -e {STATE}")

    with subtest("PureDarwin opens, and is not asked about again"):
        launch()
        press("Use PureDarwin")
        machine.wait_until_succeeds("grep -qx show /tmp/puredarwin", timeout=120)
        launch()
        machine.wait_until_succeeds("[ $(grep -cx show /tmp/puredarwin) = 2 ]", timeout=120)
        machine.fail("test -e /tmp/composed")

    with subtest("macOS is set up once chosen instead"):
        # A file opens. The setup only asks whether it may use KVM.
        machine.succeed("rm /dev/kvm", "install -m 0666 /dev/null /dev/kvm")
        launch("choose")
        press("Set up macOS anyway")
        machine.wait_until_succeeds("grep -q 'up --detach' /tmp/composed", timeout=120)
        machine.succeed(f"test -e {STATE}/not-a-mac-accepted")
        machine.wait_until_succeeds("grep -q '^port ' /tmp/podman", timeout=120)
        machine.succeed("[ $(grep -cx show /tmp/puredarwin) = 2 ]")
  '';
}
