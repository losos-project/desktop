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
  # and a sound card's NixOS machine besides.
  globalTimeout = 3 * 3600;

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
      # in its group.
      boot.kernelModules = [ "cpuidle_haltpoll" ];
      boot.kernelParams = [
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


      def counts(when):
          print("COUNTS", when, machine.succeed(
              "cut -d' ' -f1 /proc/uptime; head -1 /proc/stat; grep ^ctxt /proc/stat;"
              " grep -E '(LOC|RES|CAL|TLB):' /proc/interrupts; cat /sys/devices/system/clocksource/clocksource0/current_clocksource"
          ))


      machine.wait_for_unit("losos-peripherals.service")
      print(machine.succeed("cat /proc/cmdline; grep -m1 'model name' /proc/cpuinfo; cat /sys/devices/system/cpu/cpuidle/current_driver /sys/devices/system/cpu/cpuidle/current_governor || true"))
      counts("start")
      with subtest("TRIAL sys-usb up"):
          s = plug("usb-storage")
          wait(routed("sys-files"), "sys-usb up for the rest")
      counts("sys-usb")
      with subtest("TRIAL sound"):
          a_sound_card_gets_a_machine()
      counts("sound")
    ''
  ];
}
