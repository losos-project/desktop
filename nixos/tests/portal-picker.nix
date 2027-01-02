# Windows of derisk's portal on a machine with no graphics card: an app saves
# a file, and Files opens as the file picker. Then the app asks for a picture
# of an area, derisk's picker opens, and the app gets what was picked. Then it
# asks for the camera, and last GPG's pinentry asks for a passphrase: those two
# the session asks in its own prompt, and so it does a question that comes from
# the portal machine. The portal's service starts the windows, so what that service
# may not do they may not either, and they draw on the CPU here as they do in the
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

      # Started as paint@picture and paint@file.
      systemd.user.services."paint@".serviceConfig = {
        Type = "exec";
        ExecStart = "${pkgs.writers.writePython3 "paint" {
          libraries = [ pkgs.python3Packages.dbus-python ];
          flakeIgnore = [ "E501" ];
        } (builtins.readFile ./portal-picker-app.py)} %i";
      };
      systemd.user.services.machine.serviceConfig.ExecStart = "${
        pkgs.writers.writePython3 "machine-asks" { flakeIgnore = [ "E501" ]; } (
          builtins.readFile ./portal-picker-machine.py
        )
      } ${lib.getExe pkgs.losos-portal}";
      # gcr's own prompt is there too, as on a PC (desktop-services.nix).
      services.dbus.packages = [
        pkgs.derisk
        pkgs.gcr_3
      ];
      systemd.packages = [ pkgs.derisk ];
      systemd.user.services.passphrase = {
        script = ''
          # It gives up after a minute by itself, and drawing takes longer here.
          printf 'SETTIMEOUT 600\nGETPIN\n' | ${lib.getExe pkgs.pinentry-gnome3} > ~/passphrase.part
          mv ~/passphrase.part ~/passphrase.answer
        '';
      };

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

    def picked(what, window):
        """What the app gets for what it asks, once Enter is pressed in the window that opens."""
        machine.succeed(f"systemctl --user --machine=alice@ start paint@{what}.service")
        machine.wait_until_succeeds(f"{DERISK} '{{\"method\": \"state\"}}' | grep -q {window}", timeout=600)
        machine.sleep(20)
        machine.screenshot(what)
        # Pressed again until it arrives: nothing says when it is drawn.
        for _ in range(60):
            machine.send_key("ret")
            machine.sleep(5)
            if machine.execute(f"test -e /home/alice/{what}.answer")[0] == 0:
                break
        answer = machine.succeed(f"cat /home/alice/{what}.answer").split()
        # 0 is a yes; a picker that crashed counts as a no.
        assert answer[0] == "0", answer
        return answer[1].removeprefix("file://").replace("%20", " ").replace("%3A", ":")

    with subtest("an app saves under the name that Files, as the picker, was left at"):
        file = picked("file", "org.derisk.files")
        assert file == "/home/alice/drawing.png", file

    with subtest("an app gets the picture that was picked"):
        # Enter picks all of the screen.
        picture = picked("picture", "org.derisk.picker")
        machine.succeed(f"head -c 4 '{picture}' | grep -q PNG")

    def asked(unit):
        """Waits for the session's own prompt, where the unit has it ask."""
        machine.succeed(f"systemctl --user --machine=alice@ start --no-block {unit}.service")
        machine.wait_until_succeeds(f"{DERISK} '{{\"method\": \"find\", \"role\": \"dialog\"}}' | grep -q bounds", timeout=600)
        machine.sleep(20)
        machine.screenshot(unit)

    with subtest("Enter alone does not let an app use the camera"):
        asked("paint@camera")
        machine.send_key("ret")
        machine.sleep(10)
        machine.fail("test -e /home/alice/camera.answer")
        for key in ["tab", "tab", "ret"]:
            machine.send_key(key)
        machine.wait_until_succeeds("grep -qx '0 ' /home/alice/camera.answer", timeout=300)

    with subtest("GPG gets the passphrase that is typed into the session's prompt"):
        asked("passphrase")
        machine.send_chars("hunter2\n")
        machine.wait_until_succeeds("grep -qx 'D hunter2' /home/alice/passphrase.answer", timeout=300)

    with subtest("a question from the portal machine is answered in the session's prompt"):
        asked("machine")
        for key in ["tab", "tab", "ret"]:
            machine.send_key(key)
        machine.wait_until_succeeds("grep -q \"'granted': True\" /home/alice/machine.answer", timeout=300)
  '';
}
