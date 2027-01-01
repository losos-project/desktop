# Peripherals in machines of their own (peripherals.nix,
# docs/peripherals.md), worked hard. The test VM has two USB controllers:
# the driver's own, with its tablet, which the host keeps because a pointer
# is on it, and `pt`, which nothing of the host's needs, so it is sys-usb's.
# Devices are plugged into `pt` through QEMU's monitor, as a person would
# plug them into a port:
#
# - a stick wakes sys-usb, which takes the controller from the host, and
#   reaches the files machine over USB/IP; pulled out, sys-usb stops a
#   minute later and the controller is the host's again; three times over;
# - with sys-usb up, a stick in and out ten times, then six at once, twice;
# - a USB sound card gets a disposable machine, Kicksecure NixOS with a
#   sound server, which alice's PipeWire plays to; destroyed when the card
#   is pulled, and alice's sink with it;
# - a USB printer on one of the host's own ports, the kernel's printer
#   gadget on dummy_hcd, gets a Kicksecure machine with CUPS, and alice
#   prints to it from the host's CUPS; pulled, its queue goes too;
# - a USB camera, the test's own on dummy_hcd too (uvc-camera.py), gets a
#   Kicksecure machine with ffmpeg, and the host a camera alice reads a
#   frame of, streamed only while she does; pulled, the camera goes too;
# - a USB keyboard comes back to the host, from sys-usb over USB/IP;
# - sys-usb killed with a stick in it comes back, and so does the stick;
# - Settings' Bluetooth page gets BlueZ's own answer and starts nothing.
#
# The machines run under TCG: the test VM's KVM modules are kept out, as in
# machines.nix, rather than rely on nested virtualisation. The controller
# reaches sys-usb through the test VM's emulated IOMMU.
{ lib, hostPkgs, ... }:

{
  name = "losos-desktop-peripherals";
  # sys-usb boots under emulation four times over, and the files machine
  # and a sound card's NixOS machine besides. A test that hangs keeps the
  # ones after it waiting, so no longer than CI's slowest processor needs.
  globalTimeout = 2 * 3600;

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        ./emulated-guests.nix
        ../modules/network.nix
        ../modules/adblock.nix
        ../modules/hypervisor.nix
        ../modules/service-machines.nix
        ../modules/busybox-guests.nix
        ../modules/busybox-host-kernel.nix
        ../modules/passthrough.nix
        ../modules/vm-call.nix
        ../modules/network-machine.nix
        ../modules/files-machine.nix
        ../modules/peripherals.nix
      ];
      # The OS's overlay without its patched GTK and Qt, which nothing here
      # draws with (service-machines.nix does the same).
      nixpkgs.overlays = [
        (
          final: prev:
          removeAttrs (import ../pkgs final prev) [
            "gtk3"
            "gtk4"
            "qt5"
            "qt6"
          ]
        )
      ];
      # The host keeps its network card: the network machine is
      # service-machines.nix's to test. The files machine is the one the
      # sticks go to.
      losos.machines.network.enable = false;
      losos.machines.files.enable = true;

      # The emulated IOMMU passthrough needs, and the controller on its own
      # in its group. And a longer look for work than emulated-guests.nix has:
      # the sound card's part took 463 seconds with it instead of 677 on Xeon
      # 8573C, where this test ran out of time, and is a little slower elsewhere.
      boot.kernelParams = [
        "haltpoll.guest_halt_poll_ns=1000000"
        "intel_iommu=on"
        "iommu=pt"
      ];
      virtualisation = {
        cores = 4;
        memorySize = 4096;
        qemu.options = [
          "-machine q35,kernel-irqchip=split"
          "-device intel-iommu,intremap=on,caching-mode=on"
          "-device qemu-xhci,id=pt,addr=0x0e"
          "-audiodev none,id=snd"
        ];
      };

      # The console a screenshot shows: which machines run, and where each
      # device went.
      environment.systemPackages = [
        (pkgs.writeShellScriptBin "losos-test-show" ''
          printf '\033c'
          echo
          ls /run/losos-machines
          ${pkgs.jq}/bin/jq -r '.[] | "\(.busid)  \(.name)  ->  \(.machine // "host")"' \
            /run/losos-peripherals/devices.json
          lsblk -o NAME,SIZE,TRAN
          echo
          su alice -c 'XDG_RUNTIME_DIR=/run/user/1000 pactl list sinks short' 2>/dev/null
          lpstat -v 2>/dev/null
          grep -H . /sys/devices/virtual/video4linux/*/name 2>/dev/null
        '')
        pkgs.pulseaudio
        # The camera, and what reads the host's.
        pkgs.python3
        pkgs.ffmpeg-headless
      ];
      # The image's monospace font (fonts.nix): CUPS prints text with it.
      fonts.packages = [ pkgs.nerd-fonts.hack ];
      # alice signed in at the first console, for a sound card's machine to
      # be played to, and bob with only programs running, in front of nothing.
      services.pipewire = {
        enable = true;
        pulse.enable = true;
      };
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        # As the person at the seat reads a camera.
        extraGroups = [ "video" ];
      };
      users.users.bob = {
        isNormalUser = true;
        uid = 1001;
        linger = true;
      };
      services.getty = {
        autologinUser = "alice";
        autologinOnce = true;
      };
    };

  testScript = lib.concatStringsSep "\n" [
    (import ./peripherals/driving.nix { inherit hostPkgs; })
    ''
      ${builtins.readFile ./peripherals/port.py}
      ${builtins.readFile ./peripherals/sockets.py}
      machine.wait_for_unit("losos-peripherals.service")

      with subtest("pt is sys-usb's, held by the router, and nothing runs yet"):
          kept = machine.succeed("cat /run/losos-passthrough/keep")
          assert pt not in kept, kept
          assert controller_driver() == "xhci_hcd"
          machine.fail("systemctl is-active losos-service-machine-sys-usb.service")
          machine.fail("ls /run/losos-machines | grep .")

      with subtest("the kernel leaves new devices to the router, while there is one"):
          default = "/sys/bus/usb/devices/usb1/authorized_default"
          machine.wait_until_succeeds(f"grep -qx 0 {default}", timeout=60)
          machine.succeed("systemctl stop losos-peripherals.service", f"grep -qx 1 {default}")
          machine.succeed("systemctl start losos-peripherals.service")
          machine.wait_until_succeeds(f"grep -qx 0 {default}", timeout=60)

      with subtest("the machines are hidden from the Machines app"):
          machine.succeed("systemctl start losos-service-machine-sys-bluetooth.service")
          machine.succeed("grep -q '<pm:service>true</pm:service>' /run/losos-machines/sys-bluetooth.xml")
          machine.succeed("systemctl stop losos-service-machine-sys-bluetooth.service")
    ''
    (import ./peripherals/sticks.nix)
    (import ./peripherals/disposables.nix)
    ''
      with subtest("a keyboard in sys-usb comes back to the host"):
          kbd = plug("usb-kbd")
          retry(lambda _: machine.execute("grep -q 'QEMU USB Keyboard' /proc/bus/input/devices")[0] == 0, 600)
          unplug(kbd)
          retry(lambda _: machine.execute("grep -q 'QEMU USB Keyboard' /proc/bus/input/devices")[0] != 0, 300)

      with subtest("sys-usb killed with a stick in it comes back, and so does the stick"):
          machine.succeed("systemctl kill -s KILL losos-service-machine-sys-usb.service")
          machine.succeed("systemctl restart losos-service-machine-sys-usb.service")
          wait(routed("sys-files"), "the stick after sys-usb came back")

      with subtest("Bluetooth's page gets BlueZ's answer and starts nothing"):
          # The test VM has no radio, so it answers as BlueZ does when
          # there is none, rather than starting sys-bluetooth to find out.
          status, out = machine.execute("su - alice -c 'bluetoothctl show'")
          assert status == 1 and "No default controller available" in out, out
          machine.fail("systemctl is-active losos-service-machine-sys-bluetooth.service")

      unplug(s)
      wait(nothing_plugged, "the last stick to go")
      sys_usb_stopped()
      with subtest("a port a keyboard left waits for the router, however busy that is"):
          a_port_waits_for_a_busy_router()
      print(machine.succeed("journalctl -u losos-peripherals.service --no-pager | tail -200"))
    ''
  ];
}
