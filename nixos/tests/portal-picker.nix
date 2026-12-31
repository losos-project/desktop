# A window of derisk's portal on a machine with no graphics card: an app asks
# for a picture of an area, derisk's picker opens and the app gets what was
# picked. The portal's service starts the picker, so what that service may not
# do the picker may not either, and it draws on the CPU here as it does in the
# portal machine (guest/portal.nix).
#
# cage stands in for a seat and a login, as in enhanced-assistance.nix.
{ lib, ... }:

{
  name = "losos-desktop-portal-picker";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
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
      # Reading the screen's text takes minutes without KVM.
      systemd.tmpfiles.settings.derisk = {
        "/home/alice/.config".d.user = "alice";
        "/home/alice/.config/derisk".d.user = "alice";
        "/home/alice/.config/derisk/settings.conf".C = {
          user = "alice";
          mode = "0644";
          argument = "${pkgs.writeText "settings.conf" ''
            privacy.redact_screenshots = false
          ''}";
        };
        # The tour of a first login would cover the picker and take its keys.
        "/home/alice/.local".d.user = "alice";
        "/home/alice/.local/state".d.user = "alice";
        "/home/alice/.local/state/derisk".d.user = "alice";
        "/home/alice/.local/state/derisk/tutorial-seen".f.user = "alice";
      };
      environment.systemPackages = [ pkgs.derisk ];

      systemd.user.services.paint.serviceConfig = {
        Type = "exec";
        ExecStart = pkgs.writers.writePython3 "paint" {
          libraries = [ pkgs.python3Packages.dbus-python ];
          flakeIgnore = [ "E501" ];
        } (builtins.readFile ./portal-picker-app.py);
      };
      services.dbus.packages = [ pkgs.derisk ];
      systemd.packages = [ pkgs.derisk ];

      virtualisation.qemu.options = [
        "-vga none -device virtio-gpu-pci"
        "-global virtio-gpu-device.xres=640 -global virtio-gpu-device.yres=400"
      ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 3072;
      virtualisation.cores = 2;
    };

  testScript = ''
    DERISK = "XDG_RUNTIME_DIR=/run/user/1000 runuser -u alice -- derisk send"

    # As in enhanced-assistance.nix: cage can start before udev has given
    # the display to the seat, so it is started again after that, and the tree
    # names the top bar once derisk has drawn it.
    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_until_succeeds(f"{DERISK} '{{\"method\": \"tree\"}}' | grep -q 'Top bar'", timeout=900)

    with subtest("an app gets the picture that was picked"):
        machine.succeed("systemctl --user --machine=alice@ start paint.service")
        machine.wait_until_succeeds(f"{DERISK} '{{\"method\": \"state\"}}' | grep -q org.derisk.picker", timeout=600)
        # Enter picks all of the screen. Pressed again until it arrives:
        # nothing says when the picker is drawn.
        for _ in range(60):
            machine.send_key("ret")
            machine.sleep(5)
            if machine.execute("test -e /home/alice/answer")[0] == 0:
                break
        machine.screenshot("picker")
        answer = machine.succeed("cat /home/alice/answer").split()
        # 0 is a yes; a picker that crashed counts as a no.
        assert answer[0] == "0", answer
        picture = answer[1].removeprefix("file://").replace("%20", " ").replace("%3A", ":")
        machine.succeed(f"head -c 4 '{picture}' | grep -q PNG")
  '';
}
