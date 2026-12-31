# Work that needs the PC and not the person (stay-awake.nix): a session
# nobody uses locks while the work goes on, and suspends once it is done. An
# app that asks for the screen to stay on, as a film does, stops the lock too.
#
# derisk suspends after a minute here, and the suspend itself is written down
# instead: a machine in a test has nobody to wake it. cage stands in for a
# seat and a login, as in enhanced-assistance.nix.
{ lib, ... }:

{
  name = "losos-desktop-stay-awake";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/stay-awake.nix ];
      nixpkgs.overlays = [
        (import ../pkgs)
        # The image's derisk (allocator.nix), which the cache has.
        (_: prev: { derisk = prev.derisk.override { withHardenedMalloc = true; }; })
      ];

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
      # derisk runs it to learn when nobody uses the session (desktop.nix).
      environment.systemPackages = [
        pkgs.derisk
        pkgs.swayidle
      ];
      systemd.tmpfiles.settings.derisk = {
        "/home/alice/.config".d.user = "alice";
        "/home/alice/.config/derisk".d.user = "alice";
        "/home/alice/.config/derisk/settings.conf".C = {
          user = "alice";
          mode = "0644";
          argument = "${pkgs.writeText "settings.conf" ''
            power.dim_after_min = 0
            power.lock_after_min = 1
            power.suspend_after_min = 1
          ''}";
        };
      };

      # A Flatpak app's film: the portal's frontend asks derisk's backend.
      systemd.user.services.film.serviceConfig = {
        Type = "exec";
        ExecStart = pkgs.writers.writePython3 "film" {
          libraries = [ pkgs.python3Packages.dbus-python ];
          flakeIgnore = [ "E501" ];
        } (builtins.readFile ./stay-awake-film.py);
      };
      services.dbus.packages = [ pkgs.derisk ];
      systemd.packages = [ pkgs.derisk ];

      # Something the person waits for, as Windows' setup is.
      systemd.user.services.work = {
        wants = [ "losos-stay-awake@work.service" ];
        serviceConfig = {
          Type = "exec";
          ExecStart = "${lib.getExe' pkgs.coreutils "sleep"} infinity";
        };
      };
      systemd.services.systemd-suspend.serviceConfig.ExecStart = [
        ""
        "${lib.getExe' pkgs.coreutils "touch"} /run/suspended"
      ];

      # A small screen: without KVM a large one takes derisk 6 s to draw, and
      # after 5 s without a frame it takes the person to have just come back.
      virtualisation.qemu.options = [
        "-vga none -device virtio-gpu-pci"
        "-global virtio-gpu-device.xres=640 -global virtio-gpu-device.yres=400"
      ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 3072;
      virtualisation.cores = 2;
    };

  testScript = ''
    def alice(command):
        return machine.succeed(f"systemctl --user --machine=alice@ {command}")


    DERISK = "XDG_RUNTIME_DIR=/run/user/1000 runuser -u alice -- derisk send"
    LOCKS = "systemd-inhibit --list --no-legend --no-pager"
    LOCKED = "loginctl list-sessions --no-legend | awk '$3 == \"alice\" { print $1 }' | xargs -n1 loginctl show-session -P LockedHint | grep -qx yes"

    # Without KVM everything takes minutes, and cage can start before udev has
    # given the display to the seat, so it is started again after that.
    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_for_unit("user@1000.service", timeout=600)
    # A session that starts stops the portal's service, and the film's request
    # with it. Asked of the session itself: the journal has the first one's lines.
    machine.wait_until_succeeds(f"{DERISK} '{{\"method\": \"tree\"}}' | grep -q 'Top bar'", timeout=900)

    with subtest("the screen stays on while an app asks for it"):
        alice("start film.service")
        machine.wait_until_succeeds(f"{LOCKS} | grep block-weak | grep -q org.example.Film", timeout=600)
        # Twice what the lock takes.
        machine.sleep(120)
        machine.screenshot("film")
        machine.fail(LOCKED)
        alice("stop film.service")
        machine.wait_until_fails(f"{LOCKS} | grep -q org.example.Film", timeout=60)

    alice("start work.service")
    machine.wait_until_succeeds(f"{LOCKS} | grep block-weak | grep -q 'work is at work'", timeout=120)

    with subtest("the session locks, and does not suspend, while the work goes on"):
        machine.wait_until_succeeds(LOCKED, timeout=1200)
        # Due at the same minute as the lock, and looked at again after one.
        machine.sleep(150)
        machine.screenshot("locked")
        machine.fail("test -e /run/suspended")

    with subtest("it suspends once the work is done"):
        alice("stop work.service")
        machine.wait_until_fails(f"{LOCKS} | grep -q block-weak", timeout=60)
        machine.fail("systemctl --user --machine=alice@ is-failed losos-stay-awake@work.service")
        machine.wait_until_succeeds("test -e /run/suspended", timeout=300)

    with subtest("the person's own Suspend works during the work"):
        machine.succeed("rm /run/suspended")
        alice("start work.service")
        machine.wait_until_succeeds(f"{LOCKS} | grep -q block-weak", timeout=60)
        machine.succeed("systemd-run --machine=alice@ --user --wait systemctl suspend")
        machine.wait_until_succeeds("test -e /run/suspended", timeout=120)
  '';
}
