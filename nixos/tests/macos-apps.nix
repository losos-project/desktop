# macOS app support (macos-apps.nix, docs/macos-apps.md) in a real session
# of derisk's, on a computer that is not a Mac: a card says what Apple's
# licence allows, Cancel fetches nothing, each other answer starts its own
# system, and the question comes once.
#
# Nothing of macOS or PureDarwin is here. Podman, podman-compose and
# puredarwin are stand-ins that write down what they were asked, so the test
# ends where a download would start.
#
# cage stands in for a seat and a login, as in enhanced-assistance.nix.
# Only a session with --execute shows notifications, which the card is.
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
      # None is listed, before or after; one that was started has a screen.
      podman = pkgs.writeShellScriptBin "podman" ''
        echo "$@" >> /tmp/podman
        case "$*" in
          *Networks*) echo 10.89.0.2 ;;
          inspect*) [ ! -e /tmp/composed ] || echo running ;;
        esac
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
          inherit puredarwin;
          macos-app-support = prev.macos-app-support.override { podman-compose = compose; };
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
      # Both only ask whether it may use KVM.
      systemd.tmpfiles.rules = [ "f /dev/kvm 0666 root root -" ];

      virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 3072;
      # The setup asks for 35 GB; the disk takes up what is written to it.
      virtualisation.diskSize = 40960;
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


    def button(name):
        return derisk("find", role="button", name=name)["result"]["elements"]


    def launch(*args):
        machine.succeed(
            "systemd-run --uid=alice --setenv=XDG_RUNTIME_DIR=/run/user/1000"
            " --setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"
            " --setenv=HOME=/home/alice --setenv=PATH=/run/current-system/sw/bin"
            f" macos-app-support {' '.join(args)}"
        )


    def press(name):
        retry(lambda _: bool(button(name)), timeout_seconds=300)
        machine.sleep(5)
        machine.screenshot(name.lower().replace(" ", "-"))
        assert derisk("act", element=button(name)[0]["id"], action="click")["ok"]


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

    with subtest("Cancel leaves everything as it was"):
        launch()
        press("Cancel")
        machine.wait_until_fails(APP, timeout=120)
        machine.fail("test -e /tmp/composed", "test -e /tmp/puredarwin", f"test -e {STATE}")

    with subtest("PureDarwin starts, and is not asked about again"):
        launch()
        press("Use PureDarwin")
        machine.wait_until_succeeds("grep -qx run /tmp/puredarwin", timeout=120)
        machine.wait_until_fails(APP, timeout=120)
        launch()
        machine.wait_until_succeeds("[ $(grep -cx run /tmp/puredarwin) = 2 ]", timeout=120)
        launch("open", "org.example.App")
        machine.wait_until_succeeds("grep -qx 'open org.example.App' /tmp/puredarwin", timeout=120)
        machine.fail("test -e /tmp/composed")
        # What derisk's macOS app draws: PureDarwin, still to be downloaded.
        status = json.loads(
            machine.succeed(
                "runuser -u alice -- env HOME=/home/alice XDG_RUNTIME_DIR=/run/user/1000"
                " macos-app-support status"
            )
        )
        assert (status["system"], status["state"]) == ("puredarwin", "new"), status

    with subtest("macOS is set up once chosen instead"):
        launch("choose")
        retry(lambda _: bool(button("Set up macOS anyway")), timeout_seconds=300)
        # As its page in Compatibility answers, which closes the card.
        launch("answer", "macos")
        retry(lambda _: not button("Set up macOS anyway"), timeout_seconds=120)
        machine.wait_until_succeeds("grep -q 'up --detach' /tmp/composed", timeout=120)
        machine.succeed(f"test -e {STATE}/not-a-mac-accepted")
        viewer = "^unshare --rootless-netns remote-viewer .*vnc://10.89.0.2:5900$"
        machine.wait_until_succeeds(f"grep -q '{viewer}' /tmp/podman", timeout=120)
        machine.succeed("[ $(grep -cx run /tmp/puredarwin) = 2 ]")
  '';
}
